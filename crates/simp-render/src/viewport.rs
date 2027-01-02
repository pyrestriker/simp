//! Offscreen 3D viewport.
//!
//! The scene renders into its own colour and depth textures, and the colour view
//! goes to egui as a native texture. That keeps the 3D pass out of egui's render
//! pass, which has no depth attachment.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use simp_core::paint::{BlendMode, Channel, LAYER_COUNT, PaintMode, VectorChange};
use simp_core::{MESH_BASE_COLOR, Paint, PaintDab, PaintStrokeOptions, TriMesh, grid_lines};
use wgpu::util::DeviceExt;

use crate::OrbitCamera;
use crate::vector_base::VectorBaseShader;

/// Format of the viewport texture. sRGB, so egui sees display-ready colour.
pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Grid extent in metres, edge fade start in metres and spacing in metres.
const GRID_HALF: f32 = 10.0;
const GRID_FADE_START: f32 = 8.0;
const GRID_STEP: f32 = 0.5;

const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.09,
    g: 0.10,
    b: 0.12,
    a: 1.0,
};
const LIGHT: Vec3 = Vec3::new(0.4, 0.9, 0.6);
const MESH_COLOR: [f32; 4] = [
    MESH_BASE_COLOR[0],
    MESH_BASE_COLOR[1],
    MESH_BASE_COLOR[2],
    1.0,
];
const GRID_COLOR: [f32; 4] = [0.32, 0.34, 0.40, 0.55];

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Vertex {
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
}

/// Layer texture slots: 6 channels times 3 layers.
const PAINT_SLOTS: usize = simp_core::paint::CHANNEL_COUNT * LAYER_COUNT;

/// Slices allocated for the GPU layer array. It must not be a multiple of 6:
/// wgpu-hal GLES treats square D2 textures with a layer count that is a
/// multiple of 6 as cube-map arrays (`TextureDescriptor::is_cube_compatible`),
/// which breaks D2Array views and layer readback on the GL backend. One spare
/// slice keeps the 18 paint layers in a real `TEXTURE_2D_ARRAY`.
const PAINT_GPU_SLOTS: u32 = PAINT_SLOTS as u32 + 1;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct PaintDabGlobals {
    /// x = texture side in pixels.
    resolution: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct PaintDabInstance {
    center: [f32; 2],
    radius: f32,
    hardness: f32,
    alpha: f32,
    color: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PaintCompositeGlobals {
    resolution: [f32; 4],
    default_base: [f32; 4],
    default_surface: [f32; 4],
    default_emissive: [f32; 4],
    layers: [[f32; 4]; PAINT_SLOTS],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    model: [[f32; 4]; 4],
    light: [f32; 4],
    color: [f32; 4],
    /// x = has_paint, y = height_view, z = grid fade start, w = grid half extent.
    params: [f32; 4],
}

const MESH_ATTRS: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
const LINE_ATTRS: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x3];
const QUAD_ATTRS: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x2];
const DAB_ATTRS: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
    1 => Float32x2, 2 => Float32, 3 => Float32, 4 => Float32, 5 => Float32x3
];

fn mesh_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &MESH_ATTRS,
    }
}

fn line_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<[f32; 3]>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &LINE_ATTRS,
    }
}

fn quad_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<[f32; 2]>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &QUAD_ATTRS,
    }
}

fn dab_instance_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<PaintDabInstance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &DAB_ATTRS,
    }
}

fn globals_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("viewport globals"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

fn paint_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("viewport paint"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    })
}

fn paint_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    base: &wgpu::TextureView,
    surface: &wgpu::TextureView,
    emissive: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("viewport paint"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(base),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(surface),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(emissive),
            },
        ],
    })
}

fn dab_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("paint dab"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    })
}

fn composite_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("paint composite"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    })
}

/// Blend code understood by `paint_composite.wgsl` and `vector_base.wgsl`.
pub(crate) fn blend_code(blend: BlendMode) -> f32 {
    match blend {
        BlendMode::Normal => 0.0,
        BlendMode::Multiply => 1.0,
        BlendMode::Add => 2.0,
        BlendMode::Overlay => 3.0,
        BlendMode::Erase => 4.0,
    }
}

/// Uniform values for the composite pass: defaults, resolution and the
/// eighteen layer blend/opacity slots.
/// Inclusive texel bounds `[x0, y0, x1, y1]` for a live paint update.
type PaintRect = [u32; 4];

fn union_rect(a: PaintRect, b: PaintRect) -> PaintRect {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

/// True when two paints have the same mode, shared UV layout and coverage
/// version, vector source and layer metadata. Only pixel content inside live
/// dab rectangles may then differ when a live Pixel stroke is committed.
fn paint_metadata_matches(old: &Paint, new: &Paint) -> bool {
    if old.mode() != new.mode()
        || old.resolution() != new.resolution()
        || !old.shares_layout(new)
        || old.vector_source() != new.vector_source()
    {
        return false;
    }
    for channel in Channel::ALL {
        for layer_index in 0..LAYER_COUNT {
            let (Some(old_layer), Some(new_layer)) = (
                old.layer(channel, layer_index),
                new.layer(channel, layer_index),
            ) else {
                return false;
            };
            if old_layer.name != new_layer.name
                || old_layer.blend != new_layer.blend
                || old_layer.opacity != new_layer.opacity
            {
                return false;
            }
        }
    }
    true
}

/// Premultiplied GPU layer bytes for one inclusive rectangle. Rows are padded
/// to the 256-byte texture write alignment. An empty CPU layer gives zeros.
fn premultiplied_region(pixels: &[u8], size: usize, rect: PaintRect) -> Option<Vec<u8>> {
    let [x0, y0, x1, y1] = rect;
    let width = (x1.checked_sub(x0)? + 1) as usize;
    let height = (y1.checked_sub(y0)? + 1) as usize;
    if x1 as usize >= size || y1 as usize >= size {
        return None;
    }
    if !pixels.is_empty() && pixels.len() != size * size * 4 {
        return None;
    }
    let stride = (width * 4).div_ceil(256) * 256;
    let mut bytes = vec![0u8; stride * height];
    if pixels.is_empty() {
        return Some(bytes);
    }
    for row in 0..height {
        let y = y0 as usize + row;
        for col in 0..width {
            let x = x0 as usize + col;
            let at = (y * size + x) * 4;
            let px = &pixels[at..at + 4];
            let alpha = u32::from(px[3]);
            if alpha == 0 {
                continue;
            }
            let scale = |value: u8| ((u32::from(value) * alpha + 127) / 255) as u8;
            let dst = &mut bytes[row * stride + col * 4..row * stride + col * 4 + 4];
            dst[0] = scale(px[0]);
            dst[1] = scale(px[1]);
            dst[2] = scale(px[2]);
            dst[3] = px[3];
        }
    }
    Some(bytes)
}

/// Finish a live Pixel stroke without a full layer upload: copy the CPU layer
/// pixels only inside the tracked dab rectangles into the GPU layer texture,
/// then recomposite that rectangle on the GPU. Falls back to `false`
/// (the full `set_paint` path) when anything outside those layers changed.
fn sync_live_pixel_region(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    composite_pipeline: &wgpu::RenderPipeline,
    gpu: &mut PaintGpu,
    paint: &Paint,
) -> bool {
    let PaintGpu {
        resolution,
        pixel_layers,
        uploaded_paint,
        paint_live,
        live_composite_full,
        fresh,
        base_view,
        surface_view,
        emissive_view,
        ..
    } = gpu;
    if !*paint_live || *live_composite_full || *fresh || *resolution != paint.resolution() {
        return false;
    }
    let Some(pixel) = pixel_layers.as_mut() else {
        return false;
    };
    let Some(old) = uploaded_paint.as_ref() else {
        return false;
    };
    if paint.is_vector() || !paint_metadata_matches(old, paint) {
        return false;
    }
    let res = paint.resolution();
    let Some(union) = pixel
        .live_rects
        .iter()
        .flatten()
        .copied()
        .reduce(union_rect)
    else {
        return false;
    };
    if union[2] as usize >= res as usize || union[3] as usize >= res as usize {
        return false;
    }
    let layer_len = (res as usize) * (res as usize) * 4;
    for (slot, rect) in pixel.live_rects.iter().enumerate() {
        let channel = Channel::ALL[slot / LAYER_COUNT];
        let layer_index = slot % LAYER_COUNT;
        let (Some(old_layer), Some(new_layer)) = (
            old.layer(channel, layer_index),
            paint.layer(channel, layer_index),
        ) else {
            return false;
        };
        if rect.is_none() {
            if !Arc::ptr_eq(&new_layer.pixels, &old_layer.pixels) {
                return false;
            }
            let Some(uploaded) = pixel.uploaded_layers[slot].as_ref() else {
                return false;
            };
            if !Arc::ptr_eq(uploaded, &new_layer.pixels) {
                return false;
            }
        } else if !new_layer.pixels.is_empty() && new_layer.pixels.len() != layer_len {
            return false;
        }
    }
    let mut uploads: Vec<(usize, PaintRect, Vec<u8>)> = Vec::new();
    for (slot, rect) in pixel.live_rects.iter().copied().enumerate() {
        let Some(rect) = rect else {
            continue;
        };
        let channel = Channel::ALL[slot / LAYER_COUNT];
        let layer_index = slot % LAYER_COUNT;
        let layer = paint.layer(channel, layer_index).expect("checked layer");
        let Some(bytes) = premultiplied_region(&layer.pixels, res as usize, rect) else {
            return false;
        };
        uploads.push((slot, rect, bytes));
    }
    if uploads.is_empty() {
        return false;
    }
    for (slot, rect, bytes) in &uploads {
        let width = rect[2] - rect[0] + 1;
        let height = rect[3] - rect[1] + 1;
        let stride = bytes.len() / height as usize;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &pixel.layers,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: rect[0],
                    y: rect[1],
                    z: *slot as u32,
                },
                aspect: wgpu::TextureAspect::All,
            },
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride as u32),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }
    let globals = composite_globals_for(paint);
    queue.write_buffer(&pixel.composite_uniform, 0, bytemuck::bytes_of(&globals));
    queue.write_buffer(
        &pixel.dab_uniform,
        0,
        bytemuck::bytes_of(&PaintDabGlobals {
            resolution: [res as f32, res as f32, 0.0, 0.0],
        }),
    );
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("paint live sync composite"),
    });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("paint live sync composite pass"),
            color_attachments: &[
                Some(wgpu::RenderPassColorAttachment {
                    view: base_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                }),
                Some(wgpu::RenderPassColorAttachment {
                    view: surface_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                }),
                Some(wgpu::RenderPassColorAttachment {
                    view: emissive_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                }),
            ],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(composite_pipeline);
        pass.set_bind_group(0, &pixel.composite_bind_group, &[]);
        pass.set_scissor_rect(
            union[0],
            union[1],
            union[2] - union[0] + 1,
            union[3] - union[1] + 1,
        );
        pass.draw(0..3, 0..1);
    }
    queue.submit([encoder.finish()]);
    for (slot, _, _) in &uploads {
        let channel = Channel::ALL[*slot / LAYER_COUNT];
        let layer_index = *slot % LAYER_COUNT;
        let layer = paint.layer(channel, layer_index).expect("checked layer");
        pixel.uploaded_layers[*slot] = Some(layer.pixels.clone());
        pixel.live_rects[*slot] = None;
    }
    *uploaded_paint = Some(paint.clone());
    *paint_live = false;
    true
}

fn composite_globals_for(paint: &Paint) -> PaintCompositeGlobals {
    let size = paint.resolution();
    let mut globals = PaintCompositeGlobals::zeroed();
    globals.resolution = [size as f32, size as f32, 0.0, 0.0];
    let base_default = simp_core::paint::channel_default_rgb(Channel::Base);
    let rough_default = simp_core::paint::channel_default_rgb(Channel::Roughness)[0];
    let metal_default = simp_core::paint::channel_default_rgb(Channel::Metalness)[0];
    let height_default = simp_core::paint::channel_default_rgb(Channel::Height)[0];
    let occlusion_default = simp_core::paint::channel_default_rgb(Channel::Occlusion)[0];
    let emissive_default = simp_core::paint::channel_default_rgb(Channel::Emissive);
    globals.default_base = [
        f32::from(base_default[0]) / 255.0,
        f32::from(base_default[1]) / 255.0,
        f32::from(base_default[2]) / 255.0,
        0.0,
    ];
    globals.default_surface = [
        f32::from(rough_default) / 255.0,
        f32::from(metal_default) / 255.0,
        f32::from(height_default) / 255.0,
        f32::from(occlusion_default) / 255.0,
    ];
    globals.default_emissive = [
        f32::from(emissive_default[0]) / 255.0,
        f32::from(emissive_default[1]) / 255.0,
        f32::from(emissive_default[2]) / 255.0,
        0.0,
    ];
    for channel_index in 0..simp_core::paint::CHANNEL_COUNT {
        let channel = Channel::ALL[channel_index];
        for layer_index in 0..LAYER_COUNT {
            let slot = channel_index * LAYER_COUNT + layer_index;
            let layer = paint
                .layer(channel, layer_index)
                .expect("paint layer for channel and slot");
            globals.layers[slot] = [blend_code(layer.blend), layer.opacity, 0.0, 0.0];
        }
    }
    globals
}

/// Pixel-paint GPU state: the 18-slot layer array (`PAINT_GPU_SLOTS` slices
/// allocated), the composite bind group and the dab pass bindings. Vector
/// paint does not allocate any of it.
struct PixelLayersGpu {
    /// Premultiplied RGBA8 layer texture array, channel-major then layer
    /// index. One array keeps the composite pass at two texture bindings.
    layers: wgpu::Texture,
    layer_views: [wgpu::TextureView; PAINT_SLOTS],
    composite_uniform: wgpu::Buffer,
    composite_bind_group: wgpu::BindGroup,
    dab_uniform: wgpu::Buffer,
    dab_bind_group: wgpu::BindGroup,
    uploaded_layers: [Option<Arc<Vec<u8>>>; PAINT_SLOTS],
    /// Bounds of live GPU dabs since the last CPU sync, per slot, inclusive
    /// and expanded by the composite padding ring. `set_paint` uses these to
    /// upload only the touched layer region and recomposite that rectangle.
    live_rects: [Option<PaintRect>; PAINT_SLOTS],
}

/// GPU textures and bind groups for one active paint state at a fixed size.
struct PaintGpu {
    resolution: u32,
    /// Layer array and composite/dab state, only for Pixel paint.
    pixel_layers: Option<PixelLayersGpu>,
    /// R8Unorm coverage mask, 255 where a UV triangle covers the texel.
    coverage: wgpu::Texture,
    coverage_view: wgpu::TextureView,
    /// sRGB bytes stored as `Rgba8Unorm`; the mesh shader decodes sRGB itself
    /// so the composite pass can write raw bytes on every backend (the GL
    /// backend has no texture view formats).
    base: wgpu::Texture,
    base_view: wgpu::TextureView,
    surface: wgpu::Texture,
    surface_view: wgpu::TextureView,
    emissive: wgpu::Texture,
    emissive_view: wgpu::TextureView,
    /// Version of the coverage mask last uploaded to `coverage`.
    uploaded_coverage_version: u64,
    /// Paint the image textures were last built from, for change detection.
    uploaded_paint: Option<Paint>,
    /// True when live GPU dabs or a live composite pass changed the image
    /// textures since the last `set_paint`. A live dab sync updates only its
    /// tracked rectangle; a full live composite forces the full CPU path.
    paint_live: bool,
    /// True when `update_paint_composite` recomposited all three textures
    /// since the last sync, so the next `set_paint` must take the full path.
    live_composite_full: bool,
    fresh: bool,
}

fn solid_texture(
    device: &wgpu::Device,
    label: &str,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn globals_buffer(device: &wgpu::Device, label: &str) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: std::mem::size_of::<Globals>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("viewport globals"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    })
}

/// GPU buffers for one triangle list. An empty mesh gets 0 indices and no
/// buffers.
fn mesh_buffers(
    device: &wgpu::Device,
    mesh: &TriMesh,
    name: &str,
) -> (Option<wgpu::Buffer>, Option<wgpu::Buffer>) {
    if mesh.is_empty() {
        return (None, None);
    }
    let has_uv = mesh.uvs.len() == mesh.positions.len();
    let vertices: Vec<Vertex> = mesh
        .positions
        .iter()
        .zip(mesh.normals.iter())
        .enumerate()
        .map(|(index, (p, n))| Vertex {
            pos: *p,
            normal: *n,
            uv: if has_uv { mesh.uvs[index] } else { [0.0, 0.0] },
        })
        .collect();
    let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(&format!("{name} vertices")),
        contents: bytemuck::cast_slice(&vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(&format!("{name} indices")),
        contents: bytemuck::cast_slice(&mesh.indices),
        usage: wgpu::BufferUsages::INDEX,
    });
    (Some(vertices), Some(indices))
}

/// True when the channel's pixel layers or Vector shapes differ between two
/// paint states.
fn paint_channel_changed(old: &Paint, new: &Paint, channel: Channel) -> bool {
    for layer in 0..LAYER_COUNT {
        if old.layer(channel, layer) != new.layer(channel, layer) {
            return true;
        }
        if old.vector_source().shapes(channel, layer) != new.vector_source().shapes(channel, layer)
        {
            return true;
        }
    }
    false
}

/// Write an RGBA8 rectangle into a texture at `(x, y)`. Rows are padded to the
/// 256-byte copy alignment when the rectangle is narrower than the texture.
fn write_rgba_region(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    rgba: &[u8],
) {
    let row = width as usize * 4;
    let stride = row.div_ceil(256) * 256;
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(stride as u32),
        rows_per_image: Some(height),
    };
    let copy = wgpu::TexelCopyTextureInfo {
        texture,
        mip_level: 0,
        origin: wgpu::Origin3d { x, y, z: 0 },
        aspect: wgpu::TextureAspect::All,
    };
    let extent = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    if stride == row {
        queue.write_texture(copy, rgba, layout, extent);
    } else {
        let mut padded = vec![0u8; stride * height as usize];
        for line in 0..height as usize {
            padded[line * stride..line * stride + row]
                .copy_from_slice(&rgba[line * row..(line + 1) * row]);
        }
        queue.write_texture(copy, &padded, layout, extent);
    }
}

/// Recomposite the texels that the changed Vector shapes can touch and write
/// them into the existing image textures. Returns false when the change
/// cannot be applied in place.
fn update_vector_region_textures(
    queue: &wgpu::Queue,
    gpu: &mut PaintGpu,
    paint: &Paint,
    channel: Channel,
    bounds: [f32; 4],
) -> bool {
    if gpu.resolution != paint.resolution()
        || !paint.is_unwrapped_vector()
        || bounds.iter().any(|value| !value.is_finite())
    {
        return false;
    }
    let (x0, y0, width, height) = paint.vector_region_rect(bounds);
    if width == 0 || height == 0 {
        return true;
    }
    match channel {
        Channel::Base | Channel::Emissive => {
            let Some(rgba) = paint.composite_region_rgba(channel, x0, y0, width, height) else {
                return false;
            };
            let texture = if channel == Channel::Base {
                &gpu.base
            } else {
                &gpu.emissive
            };
            write_rgba_region(queue, texture, x0, y0, width, height, &rgba);
        }
        _ => {
            let mut maps = Vec::with_capacity(4);
            for each in [
                Channel::Roughness,
                Channel::Metalness,
                Channel::Height,
                Channel::Occlusion,
            ] {
                let Some(rgba) = paint.composite_region_rgba(each, x0, y0, width, height) else {
                    return false;
                };
                maps.push(rgba);
            }
            let texels = (width * height) as usize;
            let mut packed = vec![255u8; texels * 4];
            for index in 0..texels {
                let at = index * 4;
                for (slot, map) in maps.iter().enumerate() {
                    packed[at + slot] = map[at];
                }
            }
            write_rgba_region(queue, &gpu.surface, x0, y0, width, height, &packed);
        }
    }
    true
}

/// Clip a floor grid segment to the camera view frustum in clip space.
///
/// Vulkan/Lavapipe mis-rasterizes long `LineList` segments that need clipping
/// (an endpoint behind the camera or far outside the view), which leaves holes
/// and dense bands in the floor grid. Clipping the segments on the CPU keeps
/// both endpoints inside the frustum before they reach the line rasterizer.
fn clip_grid_line(view_proj: Mat4, a: [f32; 3], b: [f32; 3]) -> Option<[[f32; 3]; 2]> {
    const DEPTH_EPS: f32 = 1.0e-4;
    let ca = view_proj * Vec3::from(a).extend(1.0);
    let cb = view_proj * Vec3::from(b).extend(1.0);
    let delta = cb - ca;
    // Each plane is f(t) = f0 + t * df >= 0 for t in 0..=1.
    let planes = [
        (ca.z - DEPTH_EPS, delta.z),
        ((ca.w - ca.z) - DEPTH_EPS, delta.w - delta.z),
        (ca.w + ca.x, delta.w + delta.x),
        (ca.w - ca.x, delta.w - delta.x),
        (ca.w + ca.y, delta.w + delta.y),
        (ca.w - ca.y, delta.w - delta.y),
    ];
    let mut t0 = 0.0_f32;
    let mut t1 = 1.0_f32;
    for (f0, df) in planes {
        if df.abs() < 1.0e-9 {
            if f0 < 0.0 {
                return None;
            }
        } else {
            let t = -f0 / df;
            if df > 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
            if t0 > t1 {
                return None;
            }
        }
    }
    let start = Vec3::from(a).lerp(Vec3::from(b), t0).to_array();
    let end = Vec3::from(a).lerp(Vec3::from(b), t1).to_array();
    Some([start, end])
}

/// Convert an sRGB colour to linear form for the sRGB target.
fn linear_color(rgb: [u8; 3]) -> [f32; 4] {
    let channel = |byte: u8| {
        let c = f32::from(byte) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    [channel(rgb[0]), channel(rgb[1]), channel(rgb[2]), 1.0]
}

pub struct Viewport {
    color: wgpu::Texture,
    color_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,
    size: [u32; 2],

    mesh_pipeline: wgpu::RenderPipeline,
    hair_pipeline: wgpu::RenderPipeline,
    grid_pipeline: wgpu::RenderPipeline,
    mesh_uniform: wgpu::Buffer,
    hair_uniform: wgpu::Buffer,
    grid_uniform: wgpu::Buffer,
    mesh_bind_group: wgpu::BindGroup,
    hair_bind_group: wgpu::BindGroup,
    grid_bind_group: wgpu::BindGroup,
    paint_layout: wgpu::BindGroupLayout,
    paint_sampler: wgpu::Sampler,
    paint_bind_group: wgpu::BindGroup,
    default_paint_bind_group: wgpu::BindGroup,
    has_paint: bool,
    height_view: bool,
    paint_gpu: Option<PaintGpu>,
    vector_base_enabled: bool,
    /// The Vector Base shader prototype, created on first enable.
    vector_base: Option<VectorBaseShader>,
    dab_layout: wgpu::BindGroupLayout,
    composite_layout: wgpu::BindGroupLayout,
    dab_over_pipeline: wgpu::RenderPipeline,
    dab_erase_pipeline: wgpu::RenderPipeline,
    composite_pipeline: wgpu::RenderPipeline,
    quad_vertices: wgpu::Buffer,
    dab_instances: wgpu::Buffer,
    dab_capacity: usize,
    mesh_vertices: Option<wgpu::Buffer>,
    mesh_indices: Option<wgpu::Buffer>,
    mesh_index_count: u32,
    mesh_buffer_uploads: u64,
    hair_vertices: Option<wgpu::Buffer>,
    hair_indices: Option<wgpu::Buffer>,
    hair_index_count: u32,
    hair_color: [f32; 4],
    grid_points: Vec<[f32; 3]>,
    grid_clipped: Vec<[f32; 3]>,
    grid_vertices: wgpu::Buffer,
}

impl Viewport {
    pub fn new(device: &wgpu::Device, mesh: &TriMesh) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("viewport shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("viewport.wgsl").into()),
        });
        let globals = globals_layout(device);
        let paint_layout = paint_layout(device);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viewport layout"),
            bind_group_layouts: &[Some(&globals), Some(&paint_layout)],
            immediate_size: 0,
        });
        let plain_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viewport plain layout"),
            bind_group_layouts: &[Some(&globals)],
            immediate_size: 0,
        });
        let paint_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("viewport paint sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let default_base =
            solid_texture(device, "default base", wgpu::TextureFormat::Rgba8UnormSrgb);
        let default_surface =
            solid_texture(device, "default surface", wgpu::TextureFormat::Rgba8Unorm);
        let default_emissive =
            solid_texture(device, "default emissive", wgpu::TextureFormat::Rgba8Unorm);
        let default_paint_bind_group = paint_bind_group(
            device,
            &paint_layout,
            &default_base,
            &default_surface,
            &default_emissive,
            &paint_sampler,
        );

        let grid_points = grid_lines(GRID_HALF, GRID_STEP);
        let grid_vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grid vertices"),
            size: (grid_points.len() * std::mem::size_of::<[f32; 3]>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let (mesh_vertices, mesh_indices) = mesh_buffers(device, mesh, "mesh");
        let mesh_uniform = globals_buffer(device, "mesh globals");
        let hair_uniform = globals_buffer(device, "hair globals");
        let grid_uniform = globals_buffer(device, "grid globals");
        let mesh_bind_group = bind_group(device, &globals, &mesh_uniform);
        let hair_bind_group = bind_group(device, &globals, &hair_uniform);
        let grid_bind_group = bind_group(device, &globals, &grid_uniform);

        let color_target = |blend| {
            Some(wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend: Some(blend),
                write_mask: wgpu::ColorWrites::ALL,
            })
        };

        let mesh_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mesh pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_mesh"),
                compilation_options: Default::default(),
                buffers: &[Some(mesh_layout())],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_mesh"),
                compilation_options: Default::default(),
                targets: &[color_target(wgpu::BlendState::REPLACE)],
            }),
            multiview_mask: None,
            cache: None,
        });

        let hair_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hair pipeline"),
            layout: Some(&plain_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_mesh"),
                compilation_options: Default::default(),
                buffers: &[Some(mesh_layout())],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_mesh_double"),
                compilation_options: Default::default(),
                targets: &[color_target(wgpu::BlendState::REPLACE)],
            }),
            multiview_mask: None,
            cache: None,
        });

        let grid_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("grid pipeline"),
            layout: Some(&plain_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_line"),
                compilation_options: Default::default(),
                buffers: &[Some(line_layout())],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_line"),
                compilation_options: Default::default(),
                targets: &[color_target(wgpu::BlendState::ALPHA_BLENDING)],
            }),
            multiview_mask: None,
            cache: None,
        });

        let dab_layout = dab_layout(device);
        let composite_layout = composite_layout(device);
        let dab_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("paint dab shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("paint_dab.wgsl").into()),
        });
        let composite_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("paint composite shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("paint_composite.wgsl").into()),
        });
        let dab_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("paint dab layout"),
            bind_group_layouts: &[Some(&dab_layout)],
            immediate_size: 0,
        });
        let composite_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("paint composite layout"),
                bind_group_layouts: &[Some(&composite_layout)],
                immediate_size: 0,
            });
        let layer_target = |blend| {
            Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8Unorm,
                blend: Some(blend),
                write_mask: wgpu::ColorWrites::ALL,
            })
        };
        let over_blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let erase_blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let dab_pipeline = |label: &str, entry: &str, blend: wgpu::BlendState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&dab_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &dab_shader,
                    entry_point: Some("vs_dab"),
                    compilation_options: Default::default(),
                    buffers: &[Some(quad_layout()), Some(dab_instance_layout())],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &dab_shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[layer_target(blend)],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let dab_over_pipeline = dab_pipeline("paint dab over pipeline", "fs_dab", over_blend);
        let dab_erase_pipeline =
            dab_pipeline("paint dab erase pipeline", "fs_dab_erase", erase_blend);
        let composite_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("paint composite pipeline"),
            layout: Some(&composite_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &composite_shader,
                entry_point: Some("vs_composite"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &composite_shader,
                entry_point: Some("fs_composite"),
                compilation_options: Default::default(),
                targets: &[
                    Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                    Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                    Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                ],
            }),
            multiview_mask: None,
            cache: None,
        });
        let quad: [[f32; 2]; 6] = [
            [-1.0, -1.0],
            [1.0, -1.0],
            [1.0, 1.0],
            [-1.0, -1.0],
            [1.0, 1.0],
            [-1.0, 1.0],
        ];
        let quad_vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("paint dab quad"),
            contents: bytemuck::cast_slice(&quad),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let dab_capacity = 64usize;
        let dab_instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("paint dab instances"),
            size: (dab_capacity * std::mem::size_of::<PaintDabInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let (color, color_view, depth_view) = create_targets(device, 16, 16);

        Self {
            color,
            color_view,
            depth_view,
            size: [16, 16],
            mesh_pipeline,
            hair_pipeline,
            grid_pipeline,
            mesh_uniform,
            hair_uniform,
            grid_uniform,
            mesh_bind_group,
            hair_bind_group,
            grid_bind_group,
            paint_layout,
            paint_sampler,
            paint_bind_group: default_paint_bind_group.clone(),
            default_paint_bind_group,
            has_paint: false,
            height_view: false,
            paint_gpu: None,
            vector_base_enabled: false,
            vector_base: None,
            dab_layout,
            composite_layout,
            dab_over_pipeline,
            dab_erase_pipeline,
            composite_pipeline,
            quad_vertices,
            dab_instances,
            dab_capacity,
            mesh_vertices,
            mesh_indices,
            mesh_index_count: mesh.indices.len() as u32,
            mesh_buffer_uploads: 0,
            hair_vertices: None,
            hair_indices: None,
            hair_index_count: 0,
            hair_color: linear_color(simp_core::hair::DEFAULT_COLOR),
            grid_clipped: Vec::with_capacity(grid_points.len()),
            grid_points,
            grid_vertices,
        }
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    pub fn color_view(&self) -> &wgpu::TextureView {
        &self.color_view
    }

    /// Replace the geometry the viewport draws. Commands call this after they
    /// change the document mesh.
    pub fn set_mesh(&mut self, device: &wgpu::Device, mesh: &TriMesh) {
        self.mesh_buffer_uploads += 1;
        let (vertices, indices) = mesh_buffers(device, mesh, "mesh");
        self.mesh_vertices = vertices;
        self.mesh_indices = indices;
        self.mesh_index_count = mesh.indices.len() as u32;
    }

    /// Number of times `set_mesh` rebuilt the GPU mesh buffers.
    pub fn mesh_buffer_uploads(&self) -> u64 {
        self.mesh_buffer_uploads
    }

    /// Replace the hair ribbon geometry and its sRGB colour. Pass the mesh from
    /// `Hair::ribbons`; an empty mesh hides the hair.
    pub fn set_hair(&mut self, device: &wgpu::Device, ribbons: &TriMesh, color: [u8; 3]) {
        let (vertices, indices) = mesh_buffers(device, ribbons, "hair");
        self.hair_vertices = vertices;
        self.hair_indices = indices;
        self.hair_index_count = ribbons.indices.len() as u32;
        self.hair_color = linear_color(color);
    }

    /// Create the GPU paint textures and bind groups for one texture size.
    /// `with_layers` allocates the layer array (18 slots, `PAINT_GPU_SLOTS`
    /// slices) and the composite and dab bindings, which only Pixel paint uses.
    fn create_paint_gpu(&self, device: &wgpu::Device, size: u32, with_layers: bool) -> PaintGpu {
        let extent = wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        };
        let coverage = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("paint coverage"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let coverage_view = coverage.create_view(&Default::default());
        let base = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("paint base"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let base_view = base.create_view(&Default::default());
        let surface = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("paint surface"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let surface_view = surface.create_view(&Default::default());
        let emissive = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("paint emissive"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let emissive_view = emissive.create_view(&Default::default());
        let pixel_layers = if with_layers {
            let layer_usage = wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC;
            let layers = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("paint layers"),
                size: wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: PAINT_GPU_SLOTS,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: layer_usage,
                view_formats: &[],
            });
            let layers_view = layers.create_view(&wgpu::TextureViewDescriptor {
                label: Some("paint layers array"),
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                base_array_layer: 0,
                array_layer_count: Some(PAINT_SLOTS as u32),
                ..Default::default()
            });
            let layer_views: [wgpu::TextureView; PAINT_SLOTS] = std::array::from_fn(|slot| {
                layers.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("paint layer"),
                    base_array_layer: slot as u32,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            });
            let composite_uniform = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("paint composite globals"),
                size: std::mem::size_of::<PaintCompositeGlobals>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let composite_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("paint composite"),
                layout: &self.composite_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: composite_uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&layers_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&coverage_view),
                    },
                ],
            });
            let dab_uniform = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("paint dab globals"),
                size: std::mem::size_of::<PaintDabGlobals>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let dab_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("paint dab"),
                layout: &self.dab_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: dab_uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&coverage_view),
                    },
                ],
            });
            Some(PixelLayersGpu {
                layers,
                layer_views,
                composite_uniform,
                composite_bind_group,
                dab_uniform,
                dab_bind_group,
                uploaded_layers: std::array::from_fn(|_| None),
                live_rects: [None; PAINT_SLOTS],
            })
        } else {
            None
        };
        PaintGpu {
            resolution: size,
            pixel_layers,
            coverage,
            coverage_view,
            base,
            base_view,
            surface,
            surface_view,
            emissive,
            emissive_view,
            uploaded_coverage_version: 0,
            uploaded_paint: None,
            paint_live: false,
            live_composite_full: false,
            fresh: true,
        }
    }

    /// True when the last Vector Base upload was rendered by the GPU shader
    /// prototype (not the CPU composite or a fallback).
    pub fn vector_base_shader_used(&self) -> bool {
        self.vector_base
            .as_ref()
            .is_some_and(|shader| shader.last_used)
    }

    /// Turn the Vector Base channel shader prototype on or off (off by
    /// default). While on, Base uploads for unwrapped Vector paint are
    /// evaluated on the GPU from shape data textures; paint the shader cannot
    /// represent falls back to the CPU composite. The shader pipelines are
    /// only created on the first enable. Toggling schedules a full paint
    /// rebuild on the next `set_paint`.
    pub fn set_vector_base_shader(&mut self, device: &wgpu::Device, enabled: bool) {
        if self.vector_base_enabled != enabled {
            self.vector_base_enabled = enabled;
            if enabled && self.vector_base.is_none() {
                self.vector_base = Some(VectorBaseShader::new(device));
            }
            if let Some(gpu) = self.paint_gpu.as_mut() {
                gpu.uploaded_paint = None;
            }
        }
    }

    /// Upload the painted layers and base colour and surface maps. `None` or
    /// inactive paint restores the flat material colour. Layer textures and
    /// bind groups are reused while the texture size stays the same, and a
    /// layer whose CPU pixels did not change is not written again. Image
    /// textures are recomposited only for channels whose paint changed; a
    /// Vector shape edit in one channel recomposites only the texels around
    /// the changed shapes.
    pub fn set_paint(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, paint: Option<&Paint>) {
        let Some(paint) = paint.filter(|paint| paint.is_active()) else {
            self.paint_bind_group = self.default_paint_bind_group.clone();
            self.has_paint = false;
            self.paint_gpu = None;
            if let Some(shader) = self.vector_base.as_mut() {
                shader.reset();
            }
            return;
        };
        let size = paint.resolution();
        let wants_pixel_layers = paint.mode() != PaintMode::Vector;
        let recreated = self.paint_gpu.as_ref().is_none_or(|gpu| {
            gpu.resolution != size || gpu.pixel_layers.is_some() != wants_pixel_layers
        });
        if recreated {
            let gpu = self.create_paint_gpu(device, size, wants_pixel_layers);
            self.paint_bind_group = paint_bind_group(
                device,
                &self.paint_layout,
                &gpu.base_view,
                &gpu.surface_view,
                &gpu.emissive_view,
                &self.paint_sampler,
            );
            self.paint_gpu = Some(gpu);
            if let Some(shader) = self.vector_base.as_mut() {
                shader.reset();
            }
        }
        let gpu = self.paint_gpu.as_mut().expect("paint gpu");
        if !recreated && sync_live_pixel_region(device, queue, &self.composite_pipeline, gpu, paint)
        {
            self.has_paint = true;
            return;
        }
        let res = size as usize;
        let extent = wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        };
        if gpu.uploaded_coverage_version != paint.coverage_version() {
            // R8 rows must honour the 256-byte copy alignment at every
            // supported resolution, so upload with a padded row stride.
            let stride = res.div_ceil(256) * 256;
            let mut bytes = vec![0u8; stride * res];
            let coverage = paint.coverage();
            for y in 0..res {
                let row = &mut bytes[y * stride..y * stride + res];
                for x in 0..res {
                    row[x] = if coverage[y * res + x] != 0 { 255 } else { 0 };
                }
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &gpu.coverage,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride as u32),
                    rows_per_image: Some(size),
                },
                extent,
            );
            gpu.uploaded_coverage_version = paint.coverage_version();
        }
        let layer_length = res * res * 4;
        let mut scratch: Vec<u8> = Vec::with_capacity(layer_length);
        if let Some(pixel) = gpu.pixel_layers.as_mut() {
            for channel_index in 0..simp_core::paint::CHANNEL_COUNT {
                let channel = Channel::ALL[channel_index];
                for layer_index in 0..LAYER_COUNT {
                    let slot = channel_index * LAYER_COUNT + layer_index;
                    let layer = paint
                        .layer(channel, layer_index)
                        .expect("paint layer for channel and slot");
                    let pixels = &layer.pixels;
                    let unchanged = pixel.uploaded_layers[slot].as_ref().is_some_and(|old| {
                        if old.is_empty() || pixels.is_empty() {
                            old.is_empty() && pixels.is_empty()
                        } else {
                            Arc::ptr_eq(old, pixels)
                        }
                    });
                    if unchanged {
                        continue;
                    }
                    scratch.clear();
                    if pixels.is_empty() {
                        if gpu.fresh {
                            // New textures start zeroed, so an empty layer needs
                            // no write on the first sync.
                            pixel.uploaded_layers[slot] = Some(pixels.clone());
                            continue;
                        }
                        scratch.resize(layer_length, 0);
                    } else {
                        for px in pixels.as_chunks::<4>().0 {
                            let alpha = u32::from(px[3]);
                            if alpha == 0 {
                                scratch.extend_from_slice(&[0, 0, 0, 0]);
                            } else {
                                let scale =
                                    |value: u8| ((u32::from(value) * alpha + 127) / 255) as u8;
                                scratch.extend_from_slice(&[
                                    scale(px[0]),
                                    scale(px[1]),
                                    scale(px[2]),
                                    px[3],
                                ]);
                            }
                        }
                    }
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &pixel.layers,
                            mip_level: 0,
                            origin: wgpu::Origin3d {
                                x: 0,
                                y: 0,
                                z: slot as u32,
                            },
                            aspect: wgpu::TextureAspect::All,
                        },
                        &scratch,
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(size * 4),
                            rows_per_image: Some(size),
                        },
                        extent,
                    );
                    pixel.uploaded_layers[slot] = Some(pixels.clone());
                }
            }
            pixel.live_rects = [None; PAINT_SLOTS];
        }
        gpu.fresh = false;
        let mut upload_base = true;
        let mut upload_surface = true;
        let mut upload_emissive = true;
        let previous = gpu.uploaded_paint.take();
        if !recreated
            && !gpu.paint_live
            && let Some(old) = previous.as_ref()
        {
            // A changed UV layout or coverage mask changes which texels show
            // each shape, so every image texture is rebuilt.
            let layout_changed = !paint.shares_layout(old);
            if !layout_changed {
                match paint.vector_change(old) {
                    VectorChange::Unchanged => {
                        upload_base = false;
                        upload_surface = false;
                        upload_emissive = false;
                    }
                    VectorChange::Region(channel, bounds) => {
                        if channel == Channel::Base && self.vector_base_enabled {
                            // The prototype shader evaluates Base from shape
                            // data, so it re-renders the whole channel.
                            upload_base = true;
                            upload_surface = false;
                            upload_emissive = false;
                        } else if update_vector_region_textures(queue, gpu, paint, channel, bounds)
                        {
                            upload_base = false;
                            upload_surface = false;
                            upload_emissive = false;
                        } else {
                            upload_base = channel == Channel::Base;
                            upload_surface = !matches!(channel, Channel::Base | Channel::Emissive);
                            upload_emissive = channel == Channel::Emissive;
                        }
                    }
                    VectorChange::Complex => {
                        upload_base = paint_channel_changed(old, paint, Channel::Base);
                        upload_emissive = paint_channel_changed(old, paint, Channel::Emissive);
                        upload_surface = [
                            Channel::Roughness,
                            Channel::Metalness,
                            Channel::Height,
                            Channel::Occlusion,
                        ]
                        .into_iter()
                        .any(|channel| paint_channel_changed(old, paint, channel));
                    }
                }
            }
        }
        if (upload_base || upload_surface || upload_emissive)
            && let Some(pixel) = gpu.pixel_layers.as_mut()
        {
            let globals = composite_globals_for(paint);
            queue.write_buffer(&pixel.composite_uniform, 0, bytemuck::bytes_of(&globals));
            queue.write_buffer(
                &pixel.dab_uniform,
                0,
                bytemuck::bytes_of(&PaintDabGlobals {
                    resolution: [size as f32, size as f32, 0.0, 0.0],
                }),
            );
        }
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size * 4),
            rows_per_image: Some(size),
        };
        if upload_base {
            let rendered = if self.vector_base_enabled && paint.is_unwrapped_vector() {
                match self.vector_base.as_mut() {
                    Some(shader) => {
                        shader.try_render(device, queue, paint, &gpu.base, &gpu.coverage_view)
                    }
                    None => false,
                }
            } else {
                if let Some(shader) = self.vector_base.as_mut() {
                    shader.last_used = false;
                }
                false
            };
            if !rendered {
                let base = paint.base_rgba();
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &gpu.base,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &base,
                    layout,
                    extent,
                );
            }
        }
        if upload_surface {
            let surface = paint.surface_rgba();
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &gpu.surface,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &surface,
                layout,
                extent,
            );
        }
        if upload_emissive {
            let emissive = paint.composite(Channel::Emissive);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &gpu.emissive,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &emissive,
                layout,
                extent,
            );
        }
        gpu.uploaded_paint = Some(paint.clone());
        gpu.paint_live = false;
        gpu.live_composite_full = false;
        self.has_paint = true;
    }

    /// Update the layer blend and opacity uniforms and recomposite the whole
    /// texture on the GPU, without a CPU composite or full texture upload.
    /// Used while dragging a layer property; the caller syncs the exact CPU
    /// composite once when the drag ends. Layer pixels and resolution must
    /// match the uploaded paint.
    pub fn update_paint_composite(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        paint: &Paint,
    ) -> bool {
        if !self.has_paint || !paint.is_active() {
            return false;
        }
        let Some(gpu) = self.paint_gpu.as_mut() else {
            return false;
        };
        let Some(pixel) = gpu.pixel_layers.as_mut() else {
            return false;
        };
        if gpu.resolution != paint.resolution() {
            return false;
        }
        let globals = composite_globals_for(paint);
        queue.write_buffer(&pixel.composite_uniform, 0, bytemuck::bytes_of(&globals));
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("paint composite update"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("paint composite update pass"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment {
                        view: &gpu.base_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &gpu.surface_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &gpu.emissive_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                ],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.composite_pipeline);
            pass.set_bind_group(0, &pixel.composite_bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
        gpu.paint_live = true;
        gpu.live_composite_full = true;
        true
    }

    /// Draw a batch of live paint dabs on the GPU: instanced brush quads go
    /// into the active layer texture, then the composite pass refreshes only
    /// the dab bounding box plus the padding border. Returns false when no
    /// paint is uploaded on the GPU or the batch changes nothing.
    pub fn paint_dabs(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        options: &PaintStrokeOptions,
        dabs: &[PaintDab],
    ) -> bool {
        if !self.has_paint
            || dabs.is_empty()
            || options.layer >= LAYER_COUNT
            || options.validate().is_err()
        {
            return false;
        }
        let Some(gpu) = self.paint_gpu.as_mut() else {
            return false;
        };
        let Some(pixel) = gpu.pixel_layers.as_mut() else {
            return false;
        };
        let res = gpu.resolution;
        let res_f = res as f32;
        let radius_px = options.radius * res_f;
        if !radius_px.is_finite() || radius_px <= 0.0 {
            return false;
        }
        let color = options.resolved_color();
        let color = [
            f32::from(color[0]) / 255.0,
            f32::from(color[1]) / 255.0,
            f32::from(color[2]) / 255.0,
        ];
        let mut instances: Vec<PaintDabInstance> = Vec::new();
        let mut min_x = res as i32;
        let mut min_y = res as i32;
        let mut max_x = -1i32;
        let mut max_y = -1i32;
        for dab in dabs {
            if !dab.uv[0].is_finite() || !dab.uv[1].is_finite() || !dab.pressure.is_finite() {
                continue;
            }
            let alpha = dab.pressure.clamp(0.0, 1.0) * options.flow * options.opacity;
            if alpha <= 0.0 {
                continue;
            }
            let cx = dab.uv[0] * res_f;
            let cy = dab.uv[1] * res_f;
            let bx0 = ((cx - radius_px).floor() as i32).max(0);
            let bx1 = ((cx + radius_px).ceil() as i32).min(res as i32 - 1);
            let by0 = ((cy - radius_px).floor() as i32).max(0);
            let by1 = ((cy + radius_px).ceil() as i32).min(res as i32 - 1);
            if bx0 > bx1 || by0 > by1 {
                continue;
            }
            min_x = min_x.min(bx0);
            min_y = min_y.min(by0);
            max_x = max_x.max(bx1);
            max_y = max_y.max(by1);
            instances.push(PaintDabInstance {
                center: [cx, cy],
                radius: radius_px,
                hardness: options.hardness,
                alpha,
                color,
            });
        }
        if instances.is_empty() || max_x < min_x || max_y < min_y {
            return false;
        }
        if instances.len() > self.dab_capacity {
            let capacity = instances.len().next_power_of_two().max(64);
            self.dab_instances = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("paint dab instances"),
                size: (capacity * std::mem::size_of::<PaintDabInstance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.dab_capacity = capacity;
        }
        queue.write_buffer(&self.dab_instances, 0, bytemuck::cast_slice(&instances));
        let slot = options.channel.index() * LAYER_COUNT + options.layer;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("paint dabs"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("paint dab pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &pixel.layer_views[slot],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(if options.erase {
                &self.dab_erase_pipeline
            } else {
                &self.dab_over_pipeline
            });
            pass.set_bind_group(0, &pixel.dab_bind_group, &[]);
            pass.set_vertex_buffer(0, self.quad_vertices.slice(..));
            pass.set_vertex_buffer(1, self.dab_instances.slice(..));
            pass.draw(0..6, 0..instances.len() as u32);
        }
        let pad = simp_core::paint::PADDING_PX as i32;
        let sx = (min_x - pad).max(0) as u32;
        let sy = (min_y - pad).max(0) as u32;
        let ex = (max_x + pad).min(res as i32 - 1) as u32;
        let ey = (max_y + pad).min(res as i32 - 1) as u32;
        let rect = [sx, sy, ex, ey];
        pixel.live_rects[slot] = Some(match pixel.live_rects[slot] {
            Some(old) => union_rect(old, rect),
            None => rect,
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("paint composite pass"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment {
                        view: &gpu.base_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &gpu.surface_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &gpu.emissive_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                ],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.composite_pipeline);
            pass.set_bind_group(0, &pixel.composite_bind_group, &[]);
            pass.set_scissor_rect(sx, sy, ex - sx + 1, ey - sy + 1);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
        // Mark the layer stale so a full sync (fallback, or a different
        // change) uploads it; a normal commit/cancel partial-syncs live_rects.
        pixel.uploaded_layers[slot] = None;
        gpu.paint_live = true;
        true
    }

    /// Show the height channel as grayscale instead of lit material.
    pub fn set_height_view(&mut self, enabled: bool) {
        self.height_view = enabled;
    }

    /// Render one frame into the colour texture.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: &OrbitCamera,
        model: Mat4,
        size: [u32; 2],
    ) {
        let size = [size[0].max(1), size[1].max(1)];
        if size != self.size {
            let (color, color_view, depth_view) = create_targets(device, size[0], size[1]);
            self.color = color;
            self.color_view = color_view;
            self.depth_view = depth_view;
            self.size = size;
        }

        let light = LIGHT.normalize();
        let view_proj = camera.view_projection(size[0] as f32 / size[1] as f32);
        let base = Globals {
            view_proj: view_proj.to_cols_array_2d(),
            model: Mat4::IDENTITY.to_cols_array_2d(),
            light: [light.x, light.y, light.z, 0.0],
            color: MESH_COLOR,
            params: [0.0; 4],
        };
        queue.write_buffer(
            &self.mesh_uniform,
            0,
            bytemuck::bytes_of(&Globals {
                model: model.to_cols_array_2d(),
                params: [
                    if self.has_paint { 1.0 } else { 0.0 },
                    if self.height_view { 1.0 } else { 0.0 },
                    0.0,
                    0.0,
                ],
                ..base
            }),
        );
        queue.write_buffer(
            &self.hair_uniform,
            0,
            bytemuck::bytes_of(&Globals {
                model: model.to_cols_array_2d(),
                color: self.hair_color,
                ..base
            }),
        );
        self.grid_clipped.clear();
        for pair in self.grid_points.as_chunks::<2>().0 {
            if let Some(segment) = clip_grid_line(view_proj, pair[0], pair[1]) {
                self.grid_clipped.extend_from_slice(&segment);
            }
        }
        let grid_vertex_count = self.grid_clipped.len() as u32;
        if !self.grid_clipped.is_empty() {
            queue.write_buffer(
                &self.grid_vertices,
                0,
                bytemuck::cast_slice(&self.grid_clipped),
            );
        }
        queue.write_buffer(
            &self.grid_uniform,
            0,
            bytemuck::bytes_of(&Globals {
                color: GRID_COLOR,
                // The line shader fades by square edge distance, not radius.
                params: [0.0, 0.0, GRID_FADE_START, GRID_HALF],
                ..base
            }),
        );

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("viewport"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("viewport pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(CLEAR),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            pass.set_pipeline(&self.grid_pipeline);
            pass.set_bind_group(0, &self.grid_bind_group, &[]);
            pass.set_vertex_buffer(0, self.grid_vertices.slice(..));
            pass.draw(0..grid_vertex_count, 0..1);

            if let (Some(vertices), Some(indices)) = (&self.mesh_vertices, &self.mesh_indices) {
                pass.set_pipeline(&self.mesh_pipeline);
                pass.set_bind_group(0, &self.mesh_bind_group, &[]);
                pass.set_bind_group(1, &self.paint_bind_group, &[]);
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.mesh_index_count, 0, 0..1);
            }

            if let (Some(vertices), Some(indices)) = (&self.hair_vertices, &self.hair_indices) {
                pass.set_pipeline(&self.hair_pipeline);
                pass.set_bind_group(0, &self.hair_bind_group, &[]);
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.hair_index_count, 0, 0..1);
            }
        }
        queue.submit([encoder.finish()]);
    }

    /// Copy the colour texture back to the CPU as RGBA8 rows.
    pub fn read_pixels(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
        let [w, h] = self.size;
        let unpadded = w as usize * 4;
        let padded = unpadded.div_ceil(256) * 256;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (padded * h as usize) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("readback"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded as u32),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);

        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv().expect("readback callback").expect("map readback");

        let view = slice.get_mapped_range().expect("readback view");
        let mut out = Vec::with_capacity(unpadded * h as usize);
        for row in view.chunks_exact(padded) {
            out.extend_from_slice(&row[..unpadded]);
        }
        drop(view);
        buffer.unmap();
        out
    }
}

fn create_targets(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView, wgpu::TextureView) {
    let extent = wgpu::Extent3d {
        width: width.max(1),
        height: height.max(1),
        depth_or_array_layers: 1,
    };
    let color = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("viewport colour"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: COLOR_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("viewport depth"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let color_view = color.create_view(&wgpu::TextureViewDescriptor::default());
    let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
    (color, color_view, depth_view)
}

#[cfg(test)]
mod tests {
    use super::*;
    use simp_core::paint::{Fill, GradientStop, ShapeInput, ShapeKind, Value};
    use simp_core::{Guide, Hair, HairSettings};
    use std::future::Future;
    use std::sync::Arc;
    use std::task::{Context, Poll, Wake, Waker};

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
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter =
            block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
        block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("test device"),
            ..Default::default()
        }))
        .ok()
    }

    /// One straight guide around `centre`, in the YZ plane facing +X.
    fn guide_hair_at(centre: Vec3) -> Hair {
        let mut hair = Hair::new(HairSettings {
            segments: 4,
            length: 0.4,
            width: 0.05,
            ..HairSettings::default()
        });
        hair.guides_mut().push(Guide {
            points: (0..=4)
                .map(|i| centre + Vec3::Y * (-0.2 + i as f32 * 0.1))
                .collect(),
            root_normal: Vec3::Y,
        });
        hair
    }

    /// Count red pixels.
    fn red_pixels(pixels: &[u8]) -> usize {
        let mut count = 0usize;
        for &[r, g, b, _] in pixels.as_chunks::<4>().0 {
            let (r, g, b) = (i16::from(r), i16::from(g), i16::from(b));
            if r > g + 50 && r > b + 50 {
                count += 1;
            }
        }
        count
    }

    /// Count bright pixels and their mean channel value.
    fn bright(pixels: &[u8]) -> (usize, f32) {
        let mut count = 0usize;
        let mut sum = 0.0f32;
        for &[r, g, b, _] in pixels.as_chunks::<4>().0 {
            if r > 160 && g > 160 && b > 160 {
                count += 1;
                sum += (f32::from(r) + f32::from(g) + f32::from(b)) / 3.0;
            }
        }
        (count, if count == 0 { 0.0 } else { sum / count as f32 })
    }

    #[test]
    fn hair_color_is_converted_from_srgb() {
        assert_eq!(linear_color([0, 0, 0]), [0.0, 0.0, 0.0, 1.0]);
        let white = linear_color([255, 255, 255]);
        assert!(white[..3].iter().all(|c| (c - 1.0).abs() < 1e-6));
        let mid = linear_color([128, 128, 128]);
        assert!((mid[0] - 0.215_86).abs() < 1e-4, "{mid:?}");
    }

    #[test]
    fn hair_ribbons_draw_from_both_sides() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let ribbons = guide_hair_at(Vec3::ZERO).ribbons();
        assert!(!ribbons.is_empty());
        let mut viewport = Viewport::new(&device, &TriMesh::default());
        viewport.set_hair(&device, &ribbons, [255, 255, 255]);

        let mut camera = OrbitCamera {
            target: Vec3::ZERO,
            distance: 2.0,
            yaw: std::f32::consts::FRAC_PI_2,
            pitch: 0.0,
            ..OrbitCamera::default()
        };
        viewport.render(&device, &queue, &camera, Mat4::IDENTITY, [256, 256]);
        let (front_count, front_mean) = bright(&viewport.read_pixels(&device, &queue));

        camera.yaw = -std::f32::consts::FRAC_PI_2;
        viewport.render(&device, &queue, &camera, Mat4::IDENTITY, [256, 256]);
        let (back_count, back_mean) = bright(&viewport.read_pixels(&device, &queue));

        assert!(
            front_count > 50,
            "the front ribbon is missing: {front_count} pixels"
        );
        assert!(
            back_count > 50,
            "the back ribbon is culled: {back_count} pixels"
        );
        assert!(
            front_mean > back_mean + 10.0,
            "the back normal is not flipped: front {front_mean:.1}, back {back_mean:.1}"
        );

        viewport.set_hair(&device, &TriMesh::default(), [255, 255, 255]);
        viewport.render(&device, &queue, &camera, Mat4::IDENTITY, [256, 256]);
        let (cleared, _) = bright(&viewport.read_pixels(&device, &queue));
        assert_eq!(cleared, 0, "empty ribbons hide the hair");
    }

    fn pixel_sum(pixels: &[u8], width: usize, x: usize, y: usize) -> i32 {
        let at = (y * width + x) * 4;
        i32::from(pixels[at]) + i32::from(pixels[at + 1]) + i32::from(pixels[at + 2])
    }

    fn project_pixel(camera: &OrbitCamera, world: Vec3, size: u32) -> (i32, i32) {
        let ndc = camera
            .project(world, 1.0)
            .expect("grid point projects in front of the camera");
        (
            ((ndc.x * 0.5 + 0.5) * size as f32) as i32,
            ((1.0 - ndc.y) * 0.5 * size as f32) as i32,
        )
    }

    fn grid_brightness(
        pixels: &[u8],
        size: u32,
        camera: &OrbitCamera,
        background: i32,
        world: Vec3,
    ) -> i32 {
        let (cx, cy) = project_pixel(camera, world, size);
        let mut best = 0i32;
        for dy in -3..=3 {
            for dx in -3..=3 {
                let x = (cx + dx).clamp(0, size as i32 - 1) as usize;
                let y = (cy + dy).clamp(0, size as i32 - 1) as usize;
                best = best.max(pixel_sum(pixels, size as usize, x, y));
            }
        }
        best - background
    }

    #[test]
    fn clipped_grid_lines_stay_inside_frustum() {
        let view_proj = OrbitCamera::default().view_projection(16.0 / 9.0);
        let inside = clip_grid_line(view_proj, [-0.5, 0.0, 0.0], [0.5, 0.0, 0.0])
            .expect("a segment near the target is visible");
        assert!((inside[0][0] + 0.5).abs() < 1.0e-6);
        assert!((inside[1][0] - 0.5).abs() < 1.0e-6);

        let clipped = clip_grid_line(view_proj, [-10.0, 0.0, 0.0], [10.0, 0.0, 0.0])
            .expect("the center grid line crosses the view");
        for point in clipped {
            let clip = view_proj * Vec3::from(point).extend(1.0);
            assert!(clip.w > 0.0, "clipped point is behind the camera: {clip:?}");
            assert!(clip.z >= 0.0 && clip.z <= clip.w + 1.0e-3);
            assert!(clip.x.abs() <= clip.w + 1.0e-3);
            assert!(clip.y.abs() <= clip.w + 1.0e-3);
        }
        assert!(
            clip_grid_line(view_proj, [5.0, 0.0, 9.0], [9.0, 0.0, 9.0]).is_none(),
            "segments wholly behind the camera are dropped"
        );
    }

    #[test]
    fn grid_is_visible_across_the_floor_with_default_camera() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mut viewport = Viewport::new(&device, &TriMesh::default());
        let camera = OrbitCamera::default();
        let size = 320u32;
        viewport.render(&device, &queue, &camera, Mat4::IDENTITY, [size, size]);
        let pixels = viewport.read_pixels(&device, &queue);
        let bytes: &[u8] = &pixels;
        let background = (0..size as usize)
            .flat_map(|y| (0..size as usize).map(move |x| pixel_sum(bytes, size as usize, x, y)))
            .min()
            .expect("the frame has pixels");
        for point in [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.5, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 0.5),
            Vec3::new(-0.5, 0.0, 0.5),
        ] {
            let value = grid_brightness(&pixels, size, &camera, background, point);
            assert!(
                value > 15,
                "floor grid is missing at {point:?} with the default camera: {value}"
            );
        }
    }

    #[test]
    fn grid_fade_follows_square_edge_not_circle() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mut viewport = Viewport::new(&device, &TriMesh::default());
        let camera = OrbitCamera {
            target: Vec3::ZERO,
            distance: 30.0,
            yaw: 0.0,
            pitch: 1.55,
            ..OrbitCamera::default()
        };
        let size = 192u32;
        viewport.render(&device, &queue, &camera, Mat4::IDENTITY, [size, size]);
        let pixels = viewport.read_pixels(&device, &queue);
        let background = pixel_sum(&pixels, size as usize, 2, 2);
        let brightness = |world: Vec3| grid_brightness(&pixels, size, &camera, background, world);
        // Both points sit on grid line intersections with the same square
        // edge distance (9 m), so a square fade gives them equal visibility.
        let edge = brightness(Vec3::new(9.0, 0.0, 0.0));
        let corner = brightness(Vec3::new(9.0, 0.0, 9.0));
        assert!(edge > 15, "the grid line near the edge is missing: {edge}");
        assert!(
            corner > 15,
            "the grid corner faded out early like a radial fade: {corner} vs edge {edge}"
        );
        assert!(
            corner * 2 >= edge && edge * 2 >= corner,
            "square corners and edges should fade together: corner {corner} vs edge {edge}"
        );
        // The fade must reach zero at the 10 m boundary, not stop early or
        // leave the edge line visible.
        let (bx, by) = project_pixel(&camera, Vec3::new(10.0, 0.0, 0.25), size);
        let boundary = pixel_sum(
            &pixels,
            size as usize,
            bx.clamp(0, size as i32 - 1) as usize,
            by.clamp(0, size as i32 - 1) as usize,
        ) - background;
        assert!(
            boundary <= 3,
            "the grid line should be transparent at the 10 m edge: {boundary}"
        );
    }

    #[test]
    fn painted_mesh_shows_base_colour_and_height_view() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let mut paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        let res = paint.resolution() as usize;
        let uv = (0..res * res)
            .find(|index| paint.coverage()[*index] != 0)
            .map(|index| {
                [
                    ((index % res) as f32 + 0.5) / res as f32,
                    ((index / res) as f32 + 0.5) / res as f32,
                ]
            })
            .expect("a covered texel");
        paint
            .fill(&simp_core::PaintFillOptions {
                channel: simp_core::Channel::Base,
                layer: 0,
                color: [255, 0, 0],
                value: 1.0,
                erase: false,
                invert: false,
                uv: None,
            })
            .expect("fill base");
        let height_options = simp_core::PaintStrokeOptions {
            channel: simp_core::Channel::Height,
            layer: 0,
            color: [255, 0, 0],
            value: 1.0,
            radius: 0.2,
            hardness: 1.0,
            flow: 1.0,
            opacity: 1.0,
            erase: false,
            invert: false,
        };
        let baked = simp_core::bake::bake_with_paint(&mesh, &Hair::default(), Some(&paint))
            .expect("bake paint");
        let mut viewport = Viewport::new(&device, &baked.mesh);
        viewport.set_paint(&device, &queue, Some(&paint));
        let camera = OrbitCamera::default();
        viewport.render(&device, &queue, &camera, Mat4::IDENTITY, [256, 256]);
        let pixels = viewport.read_pixels(&device, &queue);
        let red = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|[r, g, b, _]| {
                i16::from(*r) > i16::from(*g) + 40 && i16::from(*r) > i16::from(*b) + 40
            })
            .count();
        assert!(red > 20, "painted red must show on the mesh: {red} pixels");

        paint
            .stroke(
                &height_options,
                &[simp_core::PaintDab { uv, pressure: 1.0 }],
            )
            .expect("stroke height");
        viewport.set_paint(&device, &queue, Some(&paint));
        viewport.set_height_view(true);
        viewport.render(&device, &queue, &camera, Mat4::IDENTITY, [256, 256]);
        let pixels = viewport.read_pixels(&device, &queue);
        let colored = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|[r, g, b, _]| {
                i16::from(*r) > i16::from(*g) + 20 || i16::from(*b) > i16::from(*g) + 20
            })
            .count();
        assert_eq!(colored, 0, "height view must be grayscale");
    }

    #[test]
    fn painted_mesh_shows_occlusion_darkening_and_emissive_light() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let mut paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        let fill = |channel, color, value| simp_core::PaintFillOptions {
            channel,
            layer: 0,
            color,
            value,
            erase: false,
            invert: false,
            uv: None,
        };
        paint
            .fill(&fill(Channel::Base, [255, 255, 255], 1.0))
            .expect("white base");
        let baked = simp_core::bake::bake_with_paint(&mesh, &Hair::default(), Some(&paint))
            .expect("bake paint");
        let mut viewport = Viewport::new(&device, &baked.mesh);
        let camera = OrbitCamera::default();
        viewport.set_paint(&device, &queue, Some(&paint));
        viewport.render(&device, &queue, &camera, Mat4::IDENTITY, [256, 256]);
        let (lit, _) = bright(&viewport.read_pixels(&device, &queue));

        paint
            .fill(&fill(Channel::Occlusion, [0, 0, 0], 0.0))
            .expect("closed occlusion");
        viewport.set_paint(&device, &queue, Some(&paint));
        viewport.render(&device, &queue, &camera, Mat4::IDENTITY, [256, 256]);
        let (occluded, _) = bright(&viewport.read_pixels(&device, &queue));
        assert!(lit > 20, "the white cube is lit: {lit} bright pixels");
        assert!(
            occluded < lit,
            "black occlusion darkens the cube: {lit} bright pixels become {occluded}"
        );

        paint.clear_all();
        paint
            .fill(&fill(Channel::Base, [0, 0, 0], 1.0))
            .expect("black base");
        paint
            .fill(&fill(Channel::Emissive, [255, 0, 0], 1.0))
            .expect("red emissive");
        viewport.set_paint(&device, &queue, Some(&paint));
        viewport.render(&device, &queue, &camera, Mat4::IDENTITY, [256, 256]);
        let red = red_pixels(&viewport.read_pixels(&device, &queue));
        assert!(
            red > 20,
            "red emissive shows on a black base: {red} red pixels"
        );
    }

    /// Read one RGBA8 texture back to CPU bytes, removing row padding.
    fn read_texture_rgba(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        size: u32,
    ) -> Vec<u8> {
        let unpadded = size as usize * 4;
        let padded = unpadded.div_ceil(256) * 256;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("paint readback"),
            size: (padded * size as usize) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("paint readback"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded as u32),
                    rows_per_image: Some(size),
                },
            },
            wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv().expect("readback callback").expect("map readback");
        let view = slice.get_mapped_range().expect("readback view");
        let mut out = Vec::with_capacity(unpadded * size as usize);
        for row in view.chunks_exact(padded) {
            out.extend_from_slice(&row[..unpadded]);
        }
        drop(view);
        buffer.unmap();
        out
    }

    /// Read one R8 texture back to CPU bytes, removing row padding.
    fn read_texture_r8(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        size: u32,
    ) -> Vec<u8> {
        let unpadded = size as usize;
        let padded = unpadded.div_ceil(256) * 256;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("coverage readback"),
            size: (padded * size as usize) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("coverage readback"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded as u32),
                    rows_per_image: Some(size),
                },
            },
            wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv().expect("readback callback").expect("map readback");
        let view = slice.get_mapped_range().expect("readback view");
        let mut out = Vec::with_capacity(unpadded * size as usize);
        for row in view.chunks_exact(padded) {
            out.extend_from_slice(&row[..unpadded]);
        }
        drop(view);
        buffer.unmap();
        out
    }

    /// Read one slice of an RGBA8 texture array back to CPU bytes.
    fn read_texture_layer_rgba(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        size: u32,
        layer: u32,
    ) -> Vec<u8> {
        let unpadded = size as usize * 4;
        let padded = unpadded.div_ceil(256) * 256;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("paint layer readback"),
            size: (padded * size as usize) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("paint layer readback"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded as u32),
                    rows_per_image: Some(size),
                },
            },
            wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv().expect("readback callback").expect("map readback");
        let view = slice.get_mapped_range().expect("readback view");
        let mut out = Vec::with_capacity(unpadded * size as usize);
        for row in view.chunks_exact(padded) {
            out.extend_from_slice(&row[..unpadded]);
        }
        drop(view);
        buffer.unmap();
        out
    }

    /// The GPU layer texture layout: premultiplied RGBA8 bytes for a full
    /// square layer. An empty CPU layer is a zeroed buffer on the GPU.
    fn premultiply_layer(pixels: &[u8], size: usize) -> Vec<u8> {
        let len = size * size * 4;
        let mut out = vec![0u8; len];
        if pixels.is_empty() {
            return out;
        }
        assert_eq!(pixels.len(), len);
        for (px, dst) in pixels
            .as_chunks::<4>()
            .0
            .iter()
            .zip(out.as_chunks_mut::<4>().0)
        {
            let alpha = u32::from(px[3]);
            if alpha == 0 {
                continue;
            }
            let scale = |value: u8| ((u32::from(value) * alpha + 127) / 255) as u8;
            dst[0] = scale(px[0]);
            dst[1] = scale(px[1]);
            dst[2] = scale(px[2]);
            dst[3] = px[3];
        }
        out
    }

    #[test]
    fn pixel_layer_array_uploads_and_composites_on_gl() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let res = 64u32;
        let res_usize = res as usize;
        let mut paint = Paint::unwrap(&mesh, res).expect("unwrap");
        let index = (0..res_usize * res_usize)
            .find(|index| paint.coverage()[*index] != 0)
            .expect("a covered texel");
        paint
            .fill(&simp_core::PaintFillOptions {
                channel: Channel::Base,
                layer: 0,
                color: [200, 40, 30],
                value: 1.0,
                erase: false,
                invert: false,
                uv: None,
            })
            .expect("fill");
        let mut viewport = Viewport::new(&device, &mesh.to_triangles());
        viewport.set_paint(&device, &queue, Some(&paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        let pixel = gpu.pixel_layers.as_ref().expect("pixel layers");
        // Square 18-slice arrays are cube-map arrays on wgpu-hal GLES.
        let size = pixel.layers.size();
        assert_eq!(size.depth_or_array_layers, PAINT_GPU_SLOTS);
        assert_ne!(size.depth_or_array_layers % 6, 0);
        // Layer readback goes through copy_texture_to_buffer, which returns
        // zeros for cube-map arrays on the GL backend.
        let layer = read_texture_layer_rgba(&device, &queue, &pixel.layers, res, 0);
        let at = index * 4;
        assert_eq!(&layer[at..at + 4], &[200, 40, 30, 255]);
        assert!(viewport.update_paint_composite(&device, &queue, &paint));
        let base = read_texture_rgba(
            &device,
            &queue,
            &viewport.paint_gpu.as_ref().expect("paint gpu").base,
            res,
        );
        let cpu = paint.base_rgba();
        assert_eq!(&base[at..at + 4], &cpu[at..at + 4]);
    }

    #[test]
    fn gpu_paint_dabs_match_cpu_stroke_and_limit_the_update() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let res = 128u32;
        let res_usize = res as usize;
        let mut paint = Paint::unwrap(&mesh, res).expect("unwrap");
        let index = (0..res_usize * res_usize)
            .find(|index| paint.coverage()[*index] != 0)
            .expect("a covered texel");
        let (x, y) = (index % res_usize, index / res_usize);
        let uv = [(x as f32 + 0.5) / res as f32, (y as f32 + 0.5) / res as f32];
        let mut viewport = Viewport::new(&device, &mesh.to_triangles());
        viewport.set_paint(&device, &queue, Some(&paint));
        let before = read_texture_rgba(
            &device,
            &queue,
            &viewport.paint_gpu.as_ref().expect("paint gpu").base,
            res,
        );
        let options = PaintStrokeOptions {
            channel: Channel::Base,
            layer: 0,
            color: [230, 30, 20],
            value: 1.0,
            radius: 0.12,
            hardness: 1.0,
            flow: 1.0,
            opacity: 1.0,
            erase: false,
            invert: false,
        };
        assert!(viewport.paint_dabs(&device, &queue, &options, &[PaintDab { uv, pressure: 1.0 }]));
        let after = read_texture_rgba(
            &device,
            &queue,
            &viewport.paint_gpu.as_ref().expect("paint gpu").base,
            res,
        );
        let at = (y * res_usize + x) * 4;
        assert_eq!(
            &after[at..at + 4],
            &[230, 30, 20, 255],
            "the dab lands on the texel under its UV"
        );
        let radius_px = options.radius * res as f32;
        for py in 0..res_usize {
            for px in 0..res_usize {
                let dx = px as f32 + 0.5 - uv[0] * res as f32;
                let dy = py as f32 + 0.5 - uv[1] * res as f32;
                if (dx * dx + dy * dy).sqrt()
                    > radius_px + simp_core::paint::PADDING_PX as f32 + 1.0
                {
                    let offset = (py * res_usize + px) * 4;
                    assert_eq!(
                        &after[offset..offset + 4],
                        &before[offset..offset + 4],
                        "texel ({px}, {py}) outside the dab and padding changed"
                    );
                }
            }
        }
        let cpu_changed = paint
            .stroke(&options, &[PaintDab { uv, pressure: 1.0 }])
            .expect("cpu stroke");
        assert!(cpu_changed > 0);
        let cpu_base = paint.base_rgba();
        assert_eq!(
            &after[at..at + 4],
            &cpu_base[at..at + 4],
            "the GPU dab matches the CPU stroke at the centre"
        );

        let mut erase = options;
        erase.erase = true;
        assert!(viewport.paint_dabs(&device, &queue, &erase, &[PaintDab { uv, pressure: 1.0 }]));
        let erased = read_texture_rgba(
            &device,
            &queue,
            &viewport.paint_gpu.as_ref().expect("paint gpu").base,
            res,
        );
        let default = simp_core::paint::channel_default_rgb(Channel::Base);
        assert_eq!(&erased[at..at + 3], &default, "erase reveals the default");

        let height = PaintStrokeOptions {
            channel: Channel::Height,
            layer: 0,
            color: [0, 0, 0],
            value: 1.0,
            radius: 0.12,
            hardness: 1.0,
            flow: 1.0,
            opacity: 1.0,
            erase: false,
            invert: false,
        };
        assert!(viewport.paint_dabs(&device, &queue, &height, &[PaintDab { uv, pressure: 1.0 }]));
        let surface = read_texture_rgba(
            &device,
            &queue,
            &viewport.paint_gpu.as_ref().expect("paint gpu").surface,
            res,
        );
        assert!(
            surface[at + 2] > 250,
            "height dab fills the surface blue channel: {}",
            surface[at + 2]
        );

        let occlusion = PaintStrokeOptions {
            channel: Channel::Occlusion,
            layer: 0,
            color: [0, 0, 0],
            value: 0.25,
            radius: 0.12,
            hardness: 1.0,
            flow: 1.0,
            opacity: 1.0,
            erase: false,
            invert: false,
        };
        assert!(viewport.paint_dabs(
            &device,
            &queue,
            &occlusion,
            &[PaintDab { uv, pressure: 1.0 }]
        ));
        let surface = read_texture_rgba(
            &device,
            &queue,
            &viewport.paint_gpu.as_ref().expect("paint gpu").surface,
            res,
        );
        assert!(
            (62..=65).contains(&surface[at + 3]),
            "occlusion dab fills the surface alpha channel: {}",
            surface[at + 3]
        );

        let emissive = PaintStrokeOptions {
            channel: Channel::Emissive,
            layer: 0,
            color: [240, 120, 30],
            value: 1.0,
            radius: 0.12,
            hardness: 1.0,
            flow: 1.0,
            opacity: 1.0,
            erase: false,
            invert: false,
        };
        assert!(viewport.paint_dabs(
            &device,
            &queue,
            &emissive,
            &[PaintDab { uv, pressure: 1.0 }]
        ));
        let emissive_pixels = read_texture_rgba(
            &device,
            &queue,
            &viewport.paint_gpu.as_ref().expect("paint gpu").emissive,
            res,
        );
        assert_eq!(
            &emissive_pixels[at..at + 3],
            &[240, 120, 30],
            "emissive dab fills the emissive texture"
        );

        // Re-syncing the original paint restores the layers and composites,
        // the same path a cancelled live stroke uses.
        viewport.set_paint(&device, &queue, Some(&paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        let restored = read_texture_rgba(&device, &queue, &gpu.base, res);
        assert_eq!(&restored[at..at + 4], &cpu_base[at..at + 4]);
        let restored_surface = read_texture_rgba(&device, &queue, &gpu.surface, res);
        assert_eq!(restored_surface[at + 3], 255, "occlusion restores to open");
        let restored_emissive = read_texture_rgba(&device, &queue, &gpu.emissive, res);
        assert_eq!(
            &restored_emissive[at..at + 3],
            &[0, 0, 0],
            "emissive restores to black"
        );
    }

    #[test]
    fn gpu_paint_dabs_blend_through_layers_and_match_cpu_composite() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let res = 128u32;
        let res_usize = res as usize;
        let mut paint = Paint::unwrap(&mesh, res).expect("unwrap");
        let index = (0..res_usize * res_usize)
            .find(|index| paint.coverage()[*index] != 0)
            .expect("a covered texel");
        let (x, y) = (index % res_usize, index / res_usize);
        let uv = [(x as f32 + 0.5) / res as f32, (y as f32 + 0.5) / res as f32];
        let mut base_options = PaintStrokeOptions {
            channel: Channel::Base,
            layer: 0,
            color: [200, 80, 60],
            value: 1.0,
            radius: 0.14,
            hardness: 1.0,
            flow: 1.0,
            opacity: 1.0,
            erase: false,
            invert: false,
        };
        paint
            .stroke(&base_options, &[PaintDab { uv, pressure: 1.0 }])
            .expect("layer 0");
        paint
            .set_layer(
                Channel::Base,
                1,
                Some("Grain"),
                Some(BlendMode::Multiply),
                Some(0.75),
            )
            .expect("layer 1");
        let mut viewport = Viewport::new(&device, &mesh.to_triangles());
        viewport.set_paint(&device, &queue, Some(&paint));
        base_options.layer = 1;
        base_options.color = [128, 128, 128];
        assert!(viewport.paint_dabs(
            &device,
            &queue,
            &base_options,
            &[PaintDab { uv, pressure: 1.0 }]
        ));
        let gpu = read_texture_rgba(
            &device,
            &queue,
            &viewport.paint_gpu.as_ref().expect("paint gpu").base,
            res,
        );
        paint
            .stroke(&base_options, &[PaintDab { uv, pressure: 1.0 }])
            .expect("cpu layer 1");
        let cpu = paint.base_rgba();
        let at = (y * res_usize + x) * 4;
        for slot in 0..3 {
            let diff = i16::from(gpu[at + slot]) - i16::from(cpu[at + slot]);
            assert!(
                diff.abs() <= 2,
                "multiply layer slot {slot}: GPU {} vs CPU {} (diff {diff})",
                gpu[at + slot],
                cpu[at + slot]
            );
        }
    }

    #[test]
    fn gpu_composite_matches_cpu_for_every_blend_and_scalar_invert() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let res = 64u32;
        let res_usize = res as usize;
        let mut paint = Paint::unwrap(&mesh, res).expect("unwrap");
        let fill = |channel, layer, color, value, invert| simp_core::PaintFillOptions {
            channel,
            layer,
            color,
            value,
            erase: false,
            invert,
            uv: None,
        };
        paint
            .fill(&fill(Channel::Base, 0, [70, 140, 210], 1.0, false))
            .expect("base layer 0");
        paint
            .fill(&fill(Channel::Base, 1, [200, 100, 50], 1.0, false))
            .expect("base layer 1");
        paint
            .fill(&fill(Channel::Height, 0, [0, 0, 0], 1.0, true))
            .expect("height down");
        paint
            .fill(&fill(Channel::Roughness, 0, [0, 0, 0], 0.25, true))
            .expect("roughness");
        paint
            .fill(&fill(Channel::Occlusion, 0, [0, 0, 0], 0.4, true))
            .expect("occlusion");
        paint
            .fill(&fill(Channel::Emissive, 0, [220, 80, 30], 1.0, false))
            .expect("emissive");
        let mut viewport = Viewport::new(&device, &mesh.to_triangles());
        let compare = |paint: &Paint,
                       gpu_base: &[u8],
                       gpu_surface: &[u8],
                       gpu_emissive: &[u8],
                       label: &str| {
            let cpu_base = paint.base_rgba();
            let cpu_surface = paint.surface_rgba();
            let cpu_emissive = paint.composite(Channel::Emissive);
            let mut covered = 0usize;
            for index in 0..res_usize * res_usize {
                if paint.coverage()[index] == 0 {
                    continue;
                }
                covered += 1;
                let at = index * 4;
                for slot in 0..3 {
                    let diff =
                        (i16::from(gpu_base[at + slot]) - i16::from(cpu_base[at + slot])).abs();
                    assert!(
                        diff <= 1,
                        "{label}: base slot {slot} at {index}: GPU {:?} vs CPU {:?}",
                        &gpu_base[at..at + 3],
                        &cpu_base[at..at + 3]
                    );
                    let diff = (i16::from(gpu_surface[at + slot])
                        - i16::from(cpu_surface[at + slot]))
                    .abs();
                    assert!(
                        diff <= 1,
                        "{label}: surface slot {slot} at {index}: GPU {:?} vs CPU {:?}",
                        &gpu_surface[at..at + 3],
                        &cpu_surface[at..at + 3]
                    );
                    let diff = (i16::from(gpu_emissive[at + slot])
                        - i16::from(cpu_emissive[at + slot]))
                    .abs();
                    assert!(
                        diff <= 1,
                        "{label}: emissive slot {slot} at {index}: GPU {:?} vs CPU {:?}",
                        &gpu_emissive[at..at + 3],
                        &cpu_emissive[at..at + 3]
                    );
                }
                let diff = (i16::from(gpu_surface[at + 3]) - i16::from(cpu_surface[at + 3])).abs();
                assert!(
                    diff <= 1,
                    "{label}: occlusion at {index}: GPU {} vs CPU {}",
                    gpu_surface[at + 3],
                    cpu_surface[at + 3]
                );
            }
            assert!(covered > 0, "{label}: some texels must be covered");
        };
        for blend in BlendMode::ALL {
            paint
                .set_layer(Channel::Base, 1, None, Some(blend), Some(0.75))
                .expect("layer 1");
            viewport.set_paint(&device, &queue, Some(&paint));
            assert!(viewport.update_paint_composite(&device, &queue, &paint));
            let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
            let gpu_base = read_texture_rgba(&device, &queue, &gpu.base, res);
            let gpu_surface = read_texture_rgba(&device, &queue, &gpu.surface, res);
            let gpu_emissive = read_texture_rgba(&device, &queue, &gpu.emissive, res);
            compare(
                &paint,
                &gpu_base,
                &gpu_surface,
                &gpu_emissive,
                &format!("blend {blend:?}"),
            );
        }
        // Changing only layer opacity must update the uniform and recomposite
        // without another CPU composite or layer upload.
        paint
            .set_layer(Channel::Base, 1, None, Some(BlendMode::Normal), Some(0.25))
            .expect("layer 1 opacity");
        assert!(viewport.update_paint_composite(&device, &queue, &paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        let gpu_base = read_texture_rgba(&device, &queue, &gpu.base, res);
        let gpu_surface = read_texture_rgba(&device, &queue, &gpu.surface, res);
        let gpu_emissive = read_texture_rgba(&device, &queue, &gpu.emissive, res);
        compare(
            &paint,
            &gpu_base,
            &gpu_surface,
            &gpu_emissive,
            "opacity only",
        );
        // Roughness and occlusion ignore invert (0.25 -> 64, 0.4 -> 102);
        // inverted height paints down (0).
        let covered = paint
            .coverage()
            .iter()
            .position(|value| *value != 0)
            .expect("covered")
            * 4;
        let roughness = gpu_surface[covered];
        assert!(
            (62..=65).contains(&roughness),
            "roughness 0.25 with invert ignored: {roughness}"
        );
        assert!(
            gpu_surface[covered + 2] < 5,
            "inverted height paints down: {}",
            gpu_surface[covered + 2]
        );
        let occlusion = gpu_surface[covered + 3];
        assert!(
            (100..=103).contains(&occlusion),
            "occlusion 0.4 with invert ignored: {occlusion}"
        );
        assert_eq!(
            &gpu_emissive[covered..covered + 3],
            &[220, 80, 30],
            "emissive composite shows the painted colour"
        );
        assert!(!viewport.update_paint_composite(&device, &queue, &Paint::default()));
    }

    #[test]
    fn hair_behind_the_mesh_is_hidden() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0).to_triangles();
        let mut viewport = Viewport::new(&device, &mesh);
        let camera = OrbitCamera::default();
        let towards_eye = camera.eye().normalize();
        let size = [256, 256];

        let behind = guide_hair_at(-towards_eye * 1.2);
        viewport.set_hair(&device, &behind.ribbons(), [255, 0, 0]);
        viewport.render(&device, &queue, &camera, Mat4::IDENTITY, size);
        let hidden = red_pixels(&viewport.read_pixels(&device, &queue));
        assert_eq!(hidden, 0, "the cube hides the hair behind it");

        let front = guide_hair_at(towards_eye * 0.8);
        viewport.set_hair(&device, &front.ribbons(), [255, 0, 0]);
        viewport.render(&device, &queue, &camera, Mat4::IDENTITY, size);
        let visible = red_pixels(&viewport.read_pixels(&device, &queue));
        assert!(
            visible > 10,
            "the hair in front of the cube is visible: {visible}"
        );
    }
    fn vector_input(
        kind: simp_core::paint::ShapeKind,
        fill: simp_core::paint::Fill,
        opacity: f32,
    ) -> simp_core::paint::ShapeInput {
        simp_core::paint::ShapeInput {
            kind,
            fill,
            opacity,
        }
    }

    /// Compare the GPU Base texture with the CPU composite and return the
    /// number of differing colour channels and the maximum channel difference.
    fn base_diff(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        viewport: &Viewport,
        paint: &Paint,
    ) -> (usize, usize, u8) {
        let res = paint.resolution() as usize;
        let cpu = paint.base_rgba();
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        let shader = read_texture_rgba(device, queue, &gpu.base, res as u32);
        let coverage = paint.coverage();
        let mut covered_differing = 0usize;
        let mut differing = 0usize;
        let mut max = 0u8;
        for (index, (cpu_px, gpu_px)) in cpu
            .as_chunks::<4>()
            .0
            .iter()
            .zip(shader.as_chunks::<4>().0)
            .enumerate()
        {
            let mut worst = 0u8;
            for (&a, &b) in cpu_px.iter().zip(gpu_px) {
                let d = a.abs_diff(b);
                if d != 0 {
                    differing += 1;
                    worst = worst.max(d);
                }
            }
            if worst != 0 && coverage[index] != 0 {
                covered_differing += 1;
            }
            max = max.max(worst);
        }
        (covered_differing, differing, max)
    }

    fn shader_last_used(viewport: &Viewport) -> bool {
        viewport
            .vector_base
            .as_ref()
            .is_some_and(|shader| shader.last_used)
    }

    #[test]
    fn vector_paint_skips_pixel_layer_array() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let mut vector_paint =
            Paint::unwrap_mode(&mesh, 64, PaintMode::Vector).expect("vector unwrap");
        let mut viewport = Viewport::new(&device, &mesh.to_triangles());
        viewport.set_paint(&device, &queue, Some(&vector_paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        assert!(
            gpu.pixel_layers.is_none(),
            "Vector paint allocates no layer array"
        );
        assert!(!viewport.update_paint_composite(&device, &queue, &vector_paint));

        let pixel_paint = Paint::unwrap(&mesh, 64).expect("pixel unwrap");
        viewport.set_paint(&device, &queue, Some(&pixel_paint));
        assert!(
            viewport
                .paint_gpu
                .as_ref()
                .expect("paint gpu")
                .pixel_layers
                .is_some(),
            "Pixel paint keeps the layer array"
        );
        assert!(viewport.update_paint_composite(&device, &queue, &pixel_paint));

        viewport.set_paint(&device, &queue, Some(&vector_paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        assert!(gpu.pixel_layers.is_none());
        assert_eq!(
            read_texture_rgba(&device, &queue, &gpu.base, 64),
            vector_paint.base_rgba()
        );

        // A resolution change for Vector paint still rebuilds the textures.
        vector_paint =
            Paint::unwrap_mode(&mesh, 128, PaintMode::Vector).expect("vector unwrap 128");
        viewport.set_paint(&device, &queue, Some(&vector_paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        assert_eq!(gpu.resolution, 128);
        assert!(gpu.pixel_layers.is_none());
        assert_eq!(
            read_texture_rgba(&device, &queue, &gpu.base, 128),
            vector_paint.base_rgba()
        );
    }
    #[test]
    fn vector_base_shader_matches_cpu_composite() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let res = 128u32;
        let mut paint = Paint::unwrap_mode(&mesh, res, PaintMode::Vector).expect("vector unwrap");
        let color_fill = |rgb: [u8; 3]| Fill::Solid(Value::Color(rgb));
        let circle = |center: [f32; 2], radius: f32, rgb: [u8; 3], opacity: f32| {
            vector_input(
                ShapeKind::Circle { center, radius },
                color_fill(rgb),
                opacity,
            )
        };
        let shapes = vec![
            circle([0.3, 0.3], 0.14, [220, 40, 30], 1.0),
            vector_input(
                ShapeKind::Ellipse {
                    center: [0.6, 0.32],
                    radii: [0.16, 0.09],
                    rotation: 0.5,
                },
                color_fill([30, 160, 60]),
                1.0,
            ),
            vector_input(
                ShapeKind::Rect {
                    center: [0.45, 0.6],
                    half_size: [0.12, 0.07],
                    rotation: -0.4,
                },
                color_fill([40, 70, 210]),
                1.0,
            ),
            vector_input(
                ShapeKind::Polygon {
                    points: vec![[0.22, 0.78], [0.46, 0.74], [0.42, 0.96], [0.24, 0.94]],
                },
                color_fill([230, 190, 30]),
                1.0,
            ),
        ];
        let (base_id, height_id) = {
            let vector = paint.vector_mut().expect("vector paint");
            let ids = vector
                .add_shapes(Channel::Base, 0, &shapes)
                .expect("layer 0");
            vector
                .add_shapes(
                    Channel::Base,
                    1,
                    &[
                        circle([0.4, 0.45], 0.2, [200, 80, 200], 1.0),
                        vector_input(
                            ShapeKind::Rect {
                                center: [0.55, 0.5],
                                half_size: [0.1, 0.1],
                                rotation: 0.785,
                            },
                            color_fill([90, 200, 220]),
                            0.6,
                        ),
                    ],
                )
                .expect("layer 1");
            vector
                .add_shapes(
                    Channel::Base,
                    2,
                    &[vector_input(
                        ShapeKind::Ellipse {
                            center: [0.5, 0.5],
                            radii: [0.25, 0.12],
                            rotation: 0.2,
                        },
                        color_fill([250, 250, 250]),
                        0.5,
                    )],
                )
                .expect("layer 2");
            vector
                .add_shapes(
                    Channel::Base,
                    2,
                    &[vector_input(
                        ShapeKind::Rect {
                            center: [0.5, 0.55],
                            half_size: [0.08, 0.08],
                            rotation: 0.0,
                        },
                        color_fill([0, 0, 0]),
                        1.0,
                    )],
                )
                .expect("layer 2 rect");
            let height = vector
                .add_shapes(
                    Channel::Height,
                    0,
                    &[vector_input(
                        ShapeKind::Circle {
                            center: [0.6, 0.5],
                            radius: 0.1,
                        },
                        Fill::Solid(Value::Scalar(1.0)),
                        1.0,
                    )],
                )
                .expect("height shape");
            (ids[0], height[0])
        };
        paint
            .set_layer(
                Channel::Base,
                1,
                None,
                Some(BlendMode::Multiply),
                Some(0.85),
            )
            .expect("layer 1 props");
        paint
            .set_layer(Channel::Base, 2, None, Some(BlendMode::Overlay), Some(0.7))
            .expect("layer 2 props");

        let mut viewport = Viewport::new(&device, &mesh.to_triangles());
        viewport.set_paint(&device, &queue, Some(&paint));
        assert!(
            viewport.vector_base.is_none(),
            "prototype shader is created lazily"
        );
        assert!(!shader_last_used(&viewport), "shader is off by default");
        assert_eq!(
            read_texture_rgba(
                &device,
                &queue,
                &viewport.paint_gpu.as_ref().expect("paint gpu").base,
                res
            ),
            paint.base_rgba()
        );

        viewport.set_vector_base_shader(&device, true);
        viewport.set_paint(&device, &queue, Some(&paint));
        assert!(shader_last_used(&viewport), "shader renders Base");
        let (covered_differing, differing, max) = base_diff(&device, &queue, &viewport, &paint);
        eprintln!(
            "vector base shader: mixed layers, {covered_differing} differing covered texels, {differing} differing channels, max {max}"
        );
        assert!(max <= 1, "mixed layers: max channel difference {max}");

        // A Base shape edit uses the shader's full render instead of the CPU
        // region update, and stays within the same tolerance.
        let moved = circle([0.72, 0.68], 0.14, [220, 40, 30], 1.0);
        paint
            .vector_mut()
            .expect("vector paint")
            .update_shape(base_id, &moved)
            .expect("move base shape");
        viewport.set_paint(&device, &queue, Some(&paint));
        assert!(shader_last_used(&viewport), "shader renders Base edit");
        let (covered_differing, differing, max) = base_diff(&device, &queue, &viewport, &paint);
        eprintln!(
            "vector base shader: base edit, {covered_differing} differing covered texels, {differing} differing channels, max {max}"
        );
        assert!(max <= 1, "base edit: max channel difference {max}");

        // A Height edit keeps the CPU surface path and does not touch Base.
        let height_moved = vector_input(
            ShapeKind::Circle {
                center: [0.3, 0.5],
                radius: 0.1,
            },
            Fill::Solid(Value::Scalar(0.4)),
            1.0,
        );
        paint
            .vector_mut()
            .expect("vector paint")
            .update_shape(height_id, &height_moved)
            .expect("move height shape");
        viewport.set_paint(&device, &queue, Some(&paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        assert_eq!(
            read_texture_rgba(&device, &queue, &gpu.base, res),
            paint.base_rgba()
        );
        assert_eq!(
            read_texture_rgba(&device, &queue, &gpu.surface, res),
            paint.surface_rgba()
        );

        // Other blend modes: Overlay on the opaque layer, Add on layer 1 and
        // Normal on layer 2.
        paint
            .set_layer(Channel::Base, 0, None, Some(BlendMode::Overlay), Some(1.0))
            .expect("layer 0 props");
        paint
            .set_layer(Channel::Base, 1, None, Some(BlendMode::Add), Some(0.6))
            .expect("layer 1 props");
        paint
            .set_layer(Channel::Base, 2, None, Some(BlendMode::Normal), Some(1.0))
            .expect("layer 2 props");
        viewport.set_paint(&device, &queue, Some(&paint));
        assert!(shader_last_used(&viewport), "shader renders blend change");
        let (covered_differing, differing, max) = base_diff(&device, &queue, &viewport, &paint);
        eprintln!(
            "vector base shader: blend modes, {covered_differing} differing covered texels, {differing} differing channels, max {max}"
        );
        assert!(max <= 1, "blend modes: max channel difference {max}");

        // Erase blend on a translucent layer.
        paint
            .set_layer(Channel::Base, 2, None, Some(BlendMode::Erase), Some(0.9))
            .expect("layer 2 erase");
        viewport.set_paint(&device, &queue, Some(&paint));
        assert!(shader_last_used(&viewport), "shader renders erase blend");
        let (covered_differing, differing, max) = base_diff(&device, &queue, &viewport, &paint);
        eprintln!(
            "vector base shader: erase, {covered_differing} differing covered texels, {differing} differing channels, max {max}"
        );
        assert!(max <= 1, "erase: max channel difference {max}");

        // Turning the shader off restores the exact CPU composite.
        viewport.set_vector_base_shader(&device, false);
        viewport.set_paint(&device, &queue, Some(&paint));
        assert!(!shader_last_used(&viewport));
        assert_eq!(
            read_texture_rgba(
                &device,
                &queue,
                &viewport.paint_gpu.as_ref().expect("paint gpu").base,
                res
            ),
            paint.base_rgba()
        );
    }

    #[test]
    fn vector_base_shader_falls_back_for_unsupported_paint() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let res = 64u32;
        let mut viewport = Viewport::new(&device, &mesh.to_triangles());
        viewport.set_vector_base_shader(&device, true);

        // More than 64 shapes in one tile.
        let mut paint = Paint::unwrap_mode(&mesh, res, PaintMode::Vector).expect("vector unwrap");
        let crowded: Vec<_> = (0..70u8)
            .map(|index| {
                vector_input(
                    ShapeKind::Circle {
                        center: [0.5, 0.5],
                        radius: 0.2,
                    },
                    Fill::Solid(Value::Color([index.wrapping_mul(3), 40, 60])),
                    1.0,
                )
            })
            .collect();
        paint
            .vector_mut()
            .expect("vector paint")
            .add_shapes(Channel::Base, 0, &crowded)
            .expect("crowded tile");
        viewport.set_paint(&device, &queue, Some(&paint));
        assert!(!shader_last_used(&viewport), "over-cap tile falls back");
        assert_eq!(
            read_texture_rgba(
                &device,
                &queue,
                &viewport.paint_gpu.as_ref().expect("paint gpu").base,
                res
            ),
            paint.base_rgba()
        );

        // An empty Base set at a new resolution still renders through the
        // shader, rebuilding its scratch textures at the new size.
        let empty = Paint::unwrap_mode(&mesh, 128, PaintMode::Vector).expect("empty vector paint");
        viewport.set_paint(&device, &queue, Some(&empty));
        assert!(
            shader_last_used(&viewport),
            "empty Base renders through the shader"
        );
        assert_eq!(
            read_texture_rgba(
                &device,
                &queue,
                &viewport.paint_gpu.as_ref().expect("paint gpu").base,
                128
            ),
            empty.base_rgba()
        );

        // Pixel paint never uses the shader.
        let pixel = Paint::unwrap(&mesh, res).expect("pixel unwrap");
        viewport.set_paint(&device, &queue, Some(&pixel));
        assert!(!shader_last_used(&viewport));
    }

    #[test]
    fn vector_base_shader_handles_gradient_fills() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let res = 128u32;
        let mut paint = Paint::unwrap_mode(&mesh, res, PaintMode::Vector).expect("vector unwrap");
        let linear = Fill::Linear {
            from: [0.15, 0.2],
            to: [0.85, 0.8],
            stops: vec![
                GradientStop {
                    at: 0.0,
                    value: Value::Color([250, 30, 20]),
                },
                GradientStop {
                    at: 0.35,
                    value: Value::Color([255, 220, 40]),
                },
                GradientStop {
                    at: 0.7,
                    value: Value::Color([30, 190, 90]),
                },
                GradientStop {
                    at: 1.0,
                    value: Value::Color([20, 40, 240]),
                },
            ],
        };
        let radial_eight = Fill::Radial {
            center: [0.62, 0.4],
            radius: 0.33,
            stops: (0..8u8)
                .map(|index| GradientStop {
                    at: index as f32 / 7.0,
                    value: Value::Color([
                        index.wrapping_mul(31),
                        255 - index.wrapping_mul(23),
                        index.wrapping_mul(17).wrapping_add(40),
                    ]),
                })
                .collect(),
        };
        let radial_two = Fill::Radial {
            center: [0.3, 0.72],
            radius: 0.22,
            stops: vec![
                GradientStop {
                    at: 0.0,
                    value: Value::Color([10, 20, 30]),
                },
                GradientStop {
                    at: 1.0,
                    value: Value::Color([240, 230, 220]),
                },
            ],
        };
        let vector = paint.vector_mut().expect("vector paint");
        vector
            .add_shapes(
                Channel::Base,
                0,
                &[
                    vector_input(
                        ShapeKind::Circle {
                            center: [0.5, 0.5],
                            radius: 0.3,
                        },
                        Fill::Solid(Value::Color([60, 60, 60])),
                        1.0,
                    ),
                    vector_input(
                        ShapeKind::Ellipse {
                            center: [0.42, 0.45],
                            radii: [0.33, 0.22],
                            rotation: 0.6,
                        },
                        linear,
                        0.85,
                    ),
                ],
            )
            .expect("layer 0 shapes");
        vector
            .add_shapes(
                Channel::Base,
                1,
                &[
                    vector_input(
                        ShapeKind::Circle {
                            center: [0.62, 0.4],
                            radius: 0.3,
                        },
                        radial_eight,
                        0.9,
                    ),
                    vector_input(
                        ShapeKind::Rect {
                            center: [0.3, 0.72],
                            half_size: [0.2, 0.12],
                            rotation: -0.35,
                        },
                        radial_two,
                        0.7,
                    ),
                ],
            )
            .expect("layer 1 shapes");
        paint
            .set_layer(Channel::Base, 1, None, Some(BlendMode::Multiply), None)
            .expect("layer blend");
        // A full-opacity gradient shape alone in a layer must still take the
        // general path: a gradient fill is not opaque.
        let polygon_gradient = Fill::Radial {
            center: [0.35, 0.4],
            radius: 0.25,
            stops: vec![
                GradientStop {
                    at: 0.0,
                    value: Value::Color([255, 255, 255]),
                },
                GradientStop {
                    at: 0.5,
                    value: Value::Color([200, 60, 180]),
                },
                GradientStop {
                    at: 1.0,
                    value: Value::Color([10, 120, 200]),
                },
            ],
        };
        paint
            .vector_mut()
            .expect("vector paint")
            .add_shapes(
                Channel::Base,
                2,
                &[vector_input(
                    ShapeKind::Polygon {
                        points: vec![[0.2, 0.2], [0.55, 0.24], [0.5, 0.6], [0.18, 0.55]],
                    },
                    polygon_gradient,
                    1.0,
                )],
            )
            .expect("layer 2 polygon gradient");

        let mut viewport = Viewport::new(&device, &mesh.to_triangles());
        viewport.set_vector_base_shader(&device, true);
        viewport.set_paint(&device, &queue, Some(&paint));
        assert!(
            shader_last_used(&viewport),
            "gradients render through the shader"
        );
        let (covered, differing, max) = base_diff(&device, &queue, &viewport, &paint);
        let total = res as usize * res as usize;
        eprintln!(
            "gradient parity: differing texels {covered}/{total}, differing channels {differing}, max diff {max}"
        );
        assert!(max <= 1, "gradient shader max diff {max}");
        assert!(
            covered * 500 <= total,
            "gradient shader differs on {covered} texels"
        );

        // Toggling the shader off restores the exact CPU composite.
        viewport.set_vector_base_shader(&device, false);
        viewport.set_paint(&device, &queue, Some(&paint));
        assert!(!shader_last_used(&viewport));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        assert_eq!(
            read_texture_rgba(&device, &queue, &gpu.base, res),
            paint.base_rgba()
        );
    }

    #[test]
    fn vector_base_shader_edit_undo_redo_restores_base() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let res = 128u32;
        let mut paint = Paint::unwrap_mode(&mesh, res, PaintMode::Vector).expect("vector unwrap");
        let linear = Fill::Linear {
            from: [0.15, 0.2],
            to: [0.85, 0.8],
            stops: vec![
                GradientStop {
                    at: 0.0,
                    value: Value::Color([250, 30, 20]),
                },
                GradientStop {
                    at: 0.5,
                    value: Value::Color([255, 220, 40]),
                },
                GradientStop {
                    at: 1.0,
                    value: Value::Color([20, 40, 240]),
                },
            ],
        };
        let radial = Fill::Radial {
            center: [0.6, 0.4],
            radius: 0.3,
            stops: vec![
                GradientStop {
                    at: 0.0,
                    value: Value::Color([255, 255, 255]),
                },
                GradientStop {
                    at: 1.0,
                    value: Value::Color([30, 160, 90]),
                },
            ],
        };
        let vector = paint.vector_mut().expect("vector paint");
        let ids = vector
            .add_shapes(
                Channel::Base,
                0,
                &[
                    vector_input(
                        ShapeKind::Circle {
                            center: [0.3, 0.35],
                            radius: 0.16,
                        },
                        Fill::Solid(Value::Color([200, 180, 30])),
                        0.9,
                    ),
                    vector_input(
                        ShapeKind::Ellipse {
                            center: [0.5, 0.5],
                            radii: [0.3, 0.2],
                            rotation: 0.4,
                        },
                        linear,
                        0.85,
                    ),
                ],
            )
            .expect("layer 0 shapes");
        vector
            .add_shapes(
                Channel::Base,
                1,
                &[vector_input(
                    ShapeKind::Circle {
                        center: [0.6, 0.4],
                        radius: 0.25,
                    },
                    radial,
                    0.8,
                )],
            )
            .expect("layer 1 shape");
        paint
            .set_layer(Channel::Base, 1, None, Some(BlendMode::Multiply), None)
            .expect("layer blend");

        let mut viewport = Viewport::new(&device, &mesh.to_triangles());
        viewport.set_vector_base_shader(&device, true);
        viewport.set_paint(&device, &queue, Some(&paint));
        assert!(shader_last_used(&viewport), "initial paint uses the shader");
        let (_, _, max) = base_diff(&device, &queue, &viewport, &paint);
        assert!(max <= 1, "initial paint max diff {max}");
        let read_base = |viewport: &Viewport| {
            let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
            read_texture_rgba(&device, &queue, &gpu.base, res)
        };
        let initial_image = read_base(&viewport);

        // An edit (the app's paint.shape.update) changes the Base image.
        let mut edited = paint.clone();
        let moved = paint
            .vector_source()
            .layer(Channel::Base, 0)
            .expect("layer 0")
            .shapes[1]
            .input();
        let mut moved = moved;
        if let ShapeKind::Ellipse { center, .. } = &mut moved.kind {
            center[0] += 0.02;
            center[1] += 0.01;
        }
        edited
            .vector_mut()
            .expect("vector paint")
            .update_shape(ids[1], &moved)
            .expect("update shape");
        viewport.set_paint(&device, &queue, Some(&edited));
        assert!(shader_last_used(&viewport), "edit uses the shader");
        let (_, _, max) = base_diff(&device, &queue, &viewport, &edited);
        assert!(max <= 1, "edited paint max diff {max}");
        let edited_image = read_base(&viewport);
        assert_ne!(edited_image, initial_image, "the edit changed Base");

        // Undo restores the old paint and the exact earlier shader image.
        viewport.set_paint(&device, &queue, Some(&paint));
        assert!(shader_last_used(&viewport), "undo uses the shader");
        let (_, _, max) = base_diff(&device, &queue, &viewport, &paint);
        assert!(max <= 1, "undo max diff {max}");
        assert_eq!(read_base(&viewport), initial_image, "undo restores Base");

        // Redo restores the edited paint and its exact earlier shader image.
        viewport.set_paint(&device, &queue, Some(&edited));
        assert!(shader_last_used(&viewport), "redo uses the shader");
        let (_, _, max) = base_diff(&device, &queue, &viewport, &edited);
        assert!(max <= 1, "redo max diff {max}");
        assert_eq!(read_base(&viewport), edited_image, "redo restores Base");
    }

    #[test]
    #[ignore]
    fn vector_base_shader_cthulhu_comparison() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../shots/cthulhu-animations.simp");
        if !path.is_file() {
            eprintln!("skipped: {} is a local showcase file", path.display());
            return;
        }
        let parts = simp_core::io::DocFile::load_with_paint_and_rig(&path).expect("load cthulhu");
        let mesh = parts.mesh.to_triangles();
        let paint = parts.paint;
        assert!(paint.is_unwrapped_vector());
        let res = paint.resolution();
        let res_us = res as usize;
        let stats = crate::vector_base::stats(&paint).expect("shader eligible");
        let old_layer_bytes = 18 * res_us * res_us * 4;
        let shader_bytes = stats.data_bytes + stats.scratch_bytes;
        eprintln!(
            "cthulhu stats: shapes={} gradients={} stops={} points={} tiles={} tile_list_entries={} max_tile_shapes={}",
            stats.shapes,
            stats.gradients,
            stats.stops,
            stats.points,
            stats.tiles,
            stats.tile_list_entries,
            stats.max_tile_shapes
        );
        eprintln!(
            "GPU memory at {res}px: pixel layer array {old_layer_bytes} B ({} MiB), shader data {} B + scratch {} B = {shader_bytes} B ({} MiB)",
            old_layer_bytes / (1024 * 1024),
            stats.data_bytes,
            stats.scratch_bytes,
            shader_bytes / (1024 * 1024)
        );

        let median = |mut samples: Vec<f64>| {
            samples.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
            samples[samples.len() / 2]
        };
        let mut cpu_times = Vec::new();
        for _ in 0..5 {
            let start = std::time::Instant::now();
            let out = paint.base_rgba();
            std::hint::black_box(out.len());
            cpu_times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        let cpu_ms = median(cpu_times);

        let mut viewport = Viewport::new(&device, &mesh);
        viewport.set_paint(&device, &queue, Some(&paint));
        assert!(
            viewport.vector_base.is_none(),
            "default startup creates no prototype shader"
        );
        {
            let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
            assert!(gpu.pixel_layers.is_none(), "Vector paint skips layer array");
            assert_eq!(
                read_texture_rgba(&device, &queue, &gpu.base, res),
                paint.base_rgba()
            );
        }

        // The smallest Base shape stands in for a typical brush edit.
        let mut smallest: Option<(f32, usize, u32, ShapeKind, Fill, f32)> = None;
        for layer in 0..LAYER_COUNT {
            if let Some(record) = paint.vector_source().layer(Channel::Base, layer) {
                for shape in &record.shapes {
                    if shape.opacity <= 0.0 {
                        continue;
                    }
                    let bounds = shape.kind.bounds();
                    if !bounds.iter().all(|value| value.is_finite()) {
                        continue;
                    }
                    let area = (bounds[2] - bounds[0]) * (bounds[3] - bounds[1]);
                    if area > 0.0 && smallest.as_ref().is_none_or(|(best, ..)| area < *best) {
                        smallest = Some((
                            area,
                            layer,
                            shape.id,
                            shape.kind.clone(),
                            shape.fill.clone(),
                            shape.opacity,
                        ));
                    }
                }
            }
        }
        let (area, layer, shape_id, kind, fill, opacity) = smallest.expect("a Base shape");
        let delta = 0.004f32;
        let moved_kind = |sign: f32| -> Option<ShapeKind> {
            let mut moved = kind.clone();
            match &mut moved {
                ShapeKind::Circle { center, .. }
                | ShapeKind::Ellipse { center, .. }
                | ShapeKind::Rect { center, .. } => {
                    center[0] += sign * delta;
                    center[1] += sign * delta;
                }
                ShapeKind::Polygon { points } => {
                    for point in points.iter_mut() {
                        point[0] += sign * delta;
                        point[1] += sign * delta;
                    }
                }
            }
            (1..=2)
                .all(|index| {
                    let value = match &moved {
                        ShapeKind::Circle { center, .. }
                        | ShapeKind::Ellipse { center, .. }
                        | ShapeKind::Rect { center, .. } => center[index - 1],
                        ShapeKind::Polygon { points } => {
                            points.iter().map(|point| point[index - 1]).sum::<f32>()
                                / points.len() as f32
                        }
                    };
                    (0.0..=1.0).contains(&value)
                })
                .then_some(moved)
        };
        let mut edited = paint.clone();
        let mut applied = false;
        for sign in [1.0f32, -1.0] {
            if let Some(kind) = moved_kind(sign) {
                let input = ShapeInput {
                    kind,
                    fill: fill.clone(),
                    opacity,
                };
                if edited
                    .vector_mut()
                    .expect("vector paint")
                    .update_shape(shape_id, &input)
                    .is_ok()
                {
                    applied = true;
                    break;
                }
            }
        }
        assert!(applied, "move the smallest Base shape");
        let edited_cpu = edited.base_rgba();

        // A layer opacity change makes the change detector report Complex,
        // which rebuilds Base from scratch on the CPU in the default path.
        let mut relit = paint.clone();
        relit
            .set_layer(Channel::Base, 0, None, None, Some(0.9))
            .expect("layer opacity");
        eprintln!("smallest shape area {area:.5} on Base layer {layer}");

        let time_set_paint = |viewport: &mut Viewport, base: &Paint, next: &Paint| -> f64 {
            let mut samples = Vec::new();
            for _ in 0..5 {
                let gpu = viewport.paint_gpu.as_mut().expect("paint gpu");
                gpu.uploaded_paint = Some(base.clone());
                gpu.paint_live = false;
                let start = std::time::Instant::now();
                viewport.set_paint(&device, &queue, Some(next));
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
                samples.push(start.elapsed().as_secs_f64() * 1000.0);
            }
            median(samples)
        };

        let region_ms = time_set_paint(&mut viewport, &paint, &edited);
        {
            let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
            assert_eq!(
                read_texture_rgba(&device, &queue, &gpu.base, res),
                edited_cpu,
                "default path region update"
            );
        }
        let cpu_rebuild_ms = time_set_paint(&mut viewport, &paint, &relit);

        viewport.set_vector_base_shader(&device, true);
        assert!(
            viewport.vector_base.is_some(),
            "enabling creates the shader"
        );
        viewport.set_paint(&device, &queue, Some(&paint));
        assert!(shader_last_used(&viewport), "shader renders cthulhu Base");
        viewport
            .vector_base
            .as_mut()
            .expect("vector base shader")
            .reset();
        let mut first_times = Vec::new();
        for _ in 0..3 {
            viewport
                .vector_base
                .as_mut()
                .expect("vector base shader")
                .reset();
            let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
            let start = std::time::Instant::now();
            let ok = viewport
                .vector_base
                .as_mut()
                .expect("vector base shader")
                .try_render(&device, &queue, &paint, &gpu.base, &gpu.coverage_view);
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
            assert!(ok);
            first_times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        let first_ms = median(first_times);
        let mut render_times = Vec::new();
        for _ in 0..5 {
            let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
            let start = std::time::Instant::now();
            let ok = viewport
                .vector_base
                .as_mut()
                .expect("vector base shader")
                .try_render(&device, &queue, &paint, &gpu.base, &gpu.coverage_view);
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
            assert!(ok);
            render_times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        let render_ms = median(render_times);

        let shader_edit_ms = time_set_paint(&mut viewport, &paint, &edited);
        assert!(shader_last_used(&viewport), "shader renders Base edit");
        let shader_edit = {
            let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
            read_texture_rgba(&device, &queue, &gpu.base, res)
        };
        let shader_rebuild_ms = time_set_paint(&mut viewport, &paint, &relit);
        assert!(shader_last_used(&viewport), "shader renders Base rebuild");

        let mut differing_texels = 0usize;
        let mut differing_channels = 0usize;
        let mut max_diff = 0u8;
        let mut sum_diff = 0u64;
        let mut diff_image = vec![0u8; res_us * res_us * 4];
        for index in 0..res_us * res_us {
            let mut texel_diff = false;
            let mut any = 0u8;
            for channel in 0..4 {
                let at = index * 4 + channel;
                let d = edited_cpu[at].abs_diff(shader_edit[at]);
                if d != 0 {
                    differing_channels += 1;
                    texel_diff = true;
                    sum_diff += u64::from(d);
                    max_diff = max_diff.max(d);
                    any = any.max(d);
                }
            }
            diff_image[index * 4] = any.saturating_mul(20);
            diff_image[index * 4 + 3] = 255;
            if texel_diff {
                differing_texels += 1;
            }
        }
        assert!(
            differing_texels <= 500,
            "shader Base drifts: {differing_texels} differing texels"
        );
        assert!(
            differing_channels <= 700,
            "shader Base drifts: {differing_channels} differing channels"
        );
        assert!(max_diff <= 8, "shader Base drifts: max diff {max_diff}");
        eprintln!("compared {res}x{res} after editing the smallest Base shape");
        eprintln!(
            "differing texels: {differing_texels}, differing channels: {differing_channels}, max diff: {max_diff}, mean abs diff over all channels: {:.6}",
            sum_diff as f64 / (res_us * res_us * 4) as f64
        );
        eprintln!("CPU base_rgba() full composite: {cpu_ms:.2} ms");
        eprintln!(
            "default path set_paint, small shape edit (GPU region update): {region_ms:.2} ms"
        );
        eprintln!(
            "default path set_paint, layer opacity change (CPU full Base rebuild + upload): {cpu_rebuild_ms:.2} ms"
        );
        eprintln!(
            "shader path set_paint, small shape edit (full Base render): {shader_edit_ms:.2} ms"
        );
        eprintln!(
            "shader path set_paint, layer opacity change (full Base render): {shader_rebuild_ms:.2} ms"
        );
        eprintln!("shader try_render first call (new scratch + sample upload): {first_ms:.2} ms");
        eprintln!(
            "shader try_render steady call (build + upload + passes + poll): {render_ms:.2} ms"
        );
        let temp = std::env::temp_dir();
        let _ = std::fs::write(temp.join("cthulhu_base_cpu.rgba"), &edited_cpu);
        let _ = std::fs::write(temp.join("cthulhu_base_shader.rgba"), &shader_edit);
        let _ = std::fs::write(temp.join("cthulhu_base_diff.rgba"), &diff_image);
        eprintln!("wrote CPU/shader/diff RGBA dumps to {}", temp.display());
    }

    #[test]
    #[ignore]
    fn vector_base_shader_gradient_comparison() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let res = 512u32;
        let res_us = res as usize;
        let mut paint = Paint::unwrap_mode(&mesh, res, PaintMode::Vector).expect("vector unwrap");
        let color = |seed: u32| -> Value {
            let hash = seed.wrapping_mul(2_654_435_761);
            Value::Color([
                (hash & 255) as u8,
                ((hash >> 8) & 255) as u8,
                ((hash >> 16) & 255) as u8,
            ])
        };
        let stops = |seed: u32, count: usize| -> Vec<GradientStop> {
            (0..count)
                .map(|index| GradientStop {
                    at: index as f32 / (count - 1) as f32,
                    value: color(seed.wrapping_add(index as u32 * 17)),
                })
                .collect()
        };
        let mut layer0 = Vec::new();
        let mut layer1 = Vec::new();
        // A 16x16 grid: each cell gets a linear gradient ellipse, a solid
        // rect and a radial gradient circle. Gradient stop counts vary 2..=8.
        for gy in 0..16u32 {
            for gx in 0..16u32 {
                let cell = gy * 16 + gx;
                let cx = 0.09 + (gx as f32 + 0.5) / 16.0 * 0.82;
                let cy = 0.09 + (gy as f32 + 0.5) / 16.0 * 0.82;
                let angle = (cell as f32 * 0.37) % 6.0 - 3.0;
                layer0.push(vector_input(
                    ShapeKind::Ellipse {
                        center: [cx - 0.006, cy],
                        radii: [0.024, 0.015],
                        rotation: angle,
                    },
                    Fill::Linear {
                        from: [cx - 0.02, cy - 0.01],
                        to: [cx + 0.02, cy + 0.01],
                        stops: stops(cell * 3 + 1, 3 + cell as usize % 6),
                    },
                    0.9,
                ));
                layer0.push(vector_input(
                    ShapeKind::Rect {
                        center: [cx + 0.008, cy + 0.006],
                        half_size: [0.010, 0.016],
                        rotation: -angle,
                    },
                    Fill::Solid(color(cell * 7 + 5)),
                    0.6,
                ));
                layer1.push(vector_input(
                    ShapeKind::Circle {
                        center: [cx + 0.003, cy - 0.003],
                        radius: 0.022,
                    },
                    Fill::Radial {
                        center: [cx, cy - 0.006],
                        radius: 0.036,
                        stops: stops(cell * 5 + 11, 2 + (cell as usize * 3) % 7),
                    },
                    0.75,
                ));
            }
        }
        // One 8-stop gradient rect over the whole canvas touches every tile.
        layer1.push(vector_input(
            ShapeKind::Rect {
                center: [0.5, 0.5],
                half_size: [0.5, 0.5],
                rotation: 0.0,
            },
            Fill::Linear {
                from: [0.0, 0.0],
                to: [1.0, 1.0],
                stops: stops(9001, 8),
            },
            0.35,
        ));
        let first_gradient = layer0[0].clone();
        let vector = paint.vector_mut().expect("vector paint");
        let ids0 = vector
            .add_shapes(Channel::Base, 0, &layer0)
            .expect("layer 0 shapes");
        vector
            .add_shapes(Channel::Base, 1, &layer1)
            .expect("layer 1 shapes");
        let stats = crate::vector_base::stats(&paint).expect("gradient shader eligible");
        let old_layer_bytes = 18 * res_us * res_us * 4;
        let shader_bytes = stats.data_bytes + stats.scratch_bytes;
        eprintln!(
            "gradient stats: shapes={} gradients={} stops={} tiles={} tile_list_entries={} max_tile_shapes={}",
            stats.shapes,
            stats.gradients,
            stats.stops,
            stats.tiles,
            stats.tile_list_entries,
            stats.max_tile_shapes
        );
        eprintln!(
            "GPU memory at {res}px: pixel layer array {old_layer_bytes} B ({} MiB), shader data {} B + scratch {} B = {shader_bytes} B ({} MiB)",
            old_layer_bytes / (1024 * 1024),
            stats.data_bytes,
            stats.scratch_bytes,
            shader_bytes / (1024 * 1024)
        );

        let median = |mut samples: Vec<f64>| {
            samples.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
            samples[samples.len() / 2]
        };
        let mut cpu_times = Vec::new();
        for _ in 0..5 {
            let start = std::time::Instant::now();
            let out = paint.base_rgba();
            std::hint::black_box(out.len());
            cpu_times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        let cpu_ms = median(cpu_times);

        // A small edit to one gradient shape stands in for a typical shape
        // edit; a layer opacity change forces a full Base rebuild.
        let mut moved = first_gradient;
        if let ShapeKind::Ellipse { center, .. }
        | ShapeKind::Rect { center, .. }
        | ShapeKind::Circle { center, .. } = &mut moved.kind
        {
            center[0] += 0.0015;
            center[1] += 0.0015;
        }
        let mut edited = paint.clone();
        edited
            .vector_mut()
            .expect("vector paint")
            .update_shape(ids0[0], &moved)
            .expect("move gradient ellipse");
        let edited_cpu = edited.base_rgba();
        let mut relit = paint.clone();
        relit
            .set_layer(Channel::Base, 0, None, None, Some(0.95))
            .expect("layer opacity");
        let relit_cpu = relit.base_rgba();
        let time_set_paint = |viewport: &mut Viewport, base: &Paint, next: &Paint| -> f64 {
            let mut samples = Vec::new();
            for _ in 0..5 {
                let gpu = viewport.paint_gpu.as_mut().expect("paint gpu");
                gpu.uploaded_paint = Some(base.clone());
                gpu.paint_live = false;
                let start = std::time::Instant::now();
                viewport.set_paint(&device, &queue, Some(next));
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
                samples.push(start.elapsed().as_secs_f64() * 1000.0);
            }
            median(samples)
        };

        let mut viewport = Viewport::new(&device, &mesh.to_triangles());
        viewport.set_paint(&device, &queue, Some(&paint));
        let default_edit_ms = time_set_paint(&mut viewport, &paint, &edited);
        {
            let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
            assert_eq!(
                read_texture_rgba(&device, &queue, &gpu.base, res),
                edited_cpu,
                "default path region update"
            );
        }
        let default_ms = time_set_paint(&mut viewport, &paint, &relit);
        {
            let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
            assert_eq!(
                read_texture_rgba(&device, &queue, &gpu.base, res),
                relit_cpu,
                "default path CPU rebuild"
            );
        }

        viewport.set_vector_base_shader(&device, true);
        viewport.set_paint(&device, &queue, Some(&paint));
        assert!(shader_last_used(&viewport), "shader renders gradient Base");
        let shader_edit_ms = time_set_paint(&mut viewport, &paint, &edited);
        assert!(shader_last_used(&viewport), "shader renders gradient edit");
        let shader_ms = time_set_paint(&mut viewport, &paint, &relit);
        assert!(
            shader_last_used(&viewport),
            "shader renders gradient rebuild"
        );
        let shader_edit = {
            let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
            read_texture_rgba(&device, &queue, &gpu.base, res)
        };
        let mut render_times = Vec::new();
        for _ in 0..5 {
            let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
            let start = std::time::Instant::now();
            let ok = viewport
                .vector_base
                .as_mut()
                .expect("vector base shader")
                .try_render(&device, &queue, &relit, &gpu.base, &gpu.coverage_view);
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
            assert!(ok);
            render_times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        let render_ms = median(render_times);

        let mut differing_texels = 0usize;
        let mut differing_channels = 0usize;
        let mut max_diff = 0u8;
        let mut sum_diff = 0u64;
        for index in 0..res_us * res_us {
            let mut texel_diff = false;
            for channel in 0..4 {
                let at = index * 4 + channel;
                let d = relit_cpu[at].abs_diff(shader_edit[at]);
                if d != 0 {
                    differing_channels += 1;
                    texel_diff = true;
                    sum_diff += u64::from(d);
                    max_diff = max_diff.max(d);
                }
            }
            if texel_diff {
                differing_texels += 1;
            }
        }
        assert!(
            differing_texels * 500 <= res_us * res_us,
            "gradient shader drifts: {differing_texels} differing texels"
        );
        assert!(max_diff <= 1, "gradient shader drifts: max diff {max_diff}");
        eprintln!("compared {res}x{res} gradient-heavy paint after a layer opacity change");
        eprintln!(
            "differing texels: {differing_texels}, differing channels: {differing_channels}, max diff: {max_diff}, mean abs diff over all channels: {:.6}",
            sum_diff as f64 / (res_us * res_us * 4) as f64
        );
        eprintln!("CPU base_rgba() full composite: {cpu_ms:.2} ms");
        eprintln!(
            "default path set_paint, small gradient-shape edit (GPU region update): {default_edit_ms:.2} ms"
        );
        eprintln!(
            "default path set_paint, layer opacity change (CPU full Base rebuild + upload): {default_ms:.2} ms"
        );
        eprintln!(
            "shader path set_paint, small gradient-shape edit (full Base render): {shader_edit_ms:.2} ms"
        );
        eprintln!(
            "shader path set_paint, layer opacity change (full Base render): {shader_ms:.2} ms"
        );
        eprintln!(
            "shader try_render steady call (build + upload + passes + poll): {render_ms:.2} ms"
        );
    }

    #[test]
    fn vector_shape_edits_update_paint_textures_in_place() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let res = 128u32;
        let mut paint = Paint::unwrap_mode(&mesh, res, simp_core::paint::PaintMode::Vector)
            .expect("vector unwrap");
        let circle = |center: [f32; 2], color: [u8; 3]| simp_core::paint::ShapeInput {
            kind: simp_core::paint::ShapeKind::Circle {
                center,
                radius: 0.12,
            },
            fill: simp_core::paint::Fill::Solid(simp_core::paint::Value::Color(color)),
            opacity: 1.0,
        };
        let height_rect = |center: [f32; 2], value: f32| simp_core::paint::ShapeInput {
            kind: simp_core::paint::ShapeKind::Rect {
                center,
                half_size: [0.15, 0.1],
                rotation: 0.3,
            },
            fill: simp_core::paint::Fill::Solid(simp_core::paint::Value::Scalar(value)),
            opacity: 1.0,
        };
        let (base_id, height_id) = {
            let vector = paint.vector_mut().expect("vector paint");
            let base = vector
                .add_shapes(Channel::Base, 0, &[circle([0.3, 0.3], [220, 40, 30])])
                .expect("base shape");
            let height = vector
                .add_shapes(Channel::Height, 0, &[height_rect([0.6, 0.5], 1.0)])
                .expect("height shape");
            vector
                .add_shapes(Channel::Emissive, 0, &[circle([0.4, 0.6], [30, 80, 220])])
                .expect("emissive shape");
            (base[0], height[0])
        };
        let mut viewport = Viewport::new(&device, &mesh.to_triangles());
        viewport.set_paint(&device, &queue, Some(&paint));
        let read_all = |viewport: &Viewport| {
            let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
            (
                read_texture_rgba(&device, &queue, &gpu.base, res),
                read_texture_rgba(&device, &queue, &gpu.surface, res),
                read_texture_rgba(&device, &queue, &gpu.emissive, res),
            )
        };
        let check = |paint: &Paint, gpu: &(Vec<u8>, Vec<u8>, Vec<u8>), label: &str| {
            assert!(gpu.0 == paint.base_rgba(), "{label}: base texture");
            assert!(gpu.1 == paint.surface_rgba(), "{label}: surface texture");
            assert!(
                gpu.2 == paint.composite(Channel::Emissive),
                "{label}: emissive texture"
            );
        };
        check(&paint, &read_all(&viewport), "initial");

        // Moving one Base shape touches only that channel and a small region.
        paint
            .vector_mut()
            .unwrap()
            .update_shape(base_id, &circle([0.58, 0.62], [220, 40, 30]))
            .expect("move base shape");
        viewport.set_paint(&device, &queue, Some(&paint));
        check(&paint, &read_all(&viewport), "base move");

        // A Height shape change repacks the region of the surface texture.
        paint
            .vector_mut()
            .unwrap()
            .update_shape(height_id, &height_rect([0.3, 0.7], 0.3))
            .expect("move height shape");
        viewport.set_paint(&device, &queue, Some(&paint));
        check(&paint, &read_all(&viewport), "height move");

        // Adding an Emissive shape and removing the Base shape stay exact.
        paint
            .vector_mut()
            .unwrap()
            .add_shapes(Channel::Emissive, 0, &[circle([0.2, 0.8], [250, 250, 40])])
            .expect("add emissive shape");
        viewport.set_paint(&device, &queue, Some(&paint));
        check(&paint, &read_all(&viewport), "emissive add");

        paint
            .vector_mut()
            .unwrap()
            .remove_shape(base_id)
            .expect("remove base shape");
        viewport.set_paint(&device, &queue, Some(&paint));
        check(&paint, &read_all(&viewport), "base remove");
    }

    #[test]
    fn live_pixel_dab_commit_and_cancel_sync_only_the_dab_region() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let res = 64u32;
        let res_us = res as usize;
        let mut paint = Paint::unwrap(&mesh, res).expect("unwrap");
        let fill = |channel, color, value| simp_core::PaintFillOptions {
            channel,
            layer: 0,
            color,
            value,
            erase: false,
            invert: false,
            uv: None,
        };
        paint
            .fill(&fill(Channel::Roughness, [0, 0, 0], 0.3))
            .expect("roughness");
        paint
            .fill(&fill(Channel::Emissive, [40, 80, 120], 1.0))
            .expect("emissive");
        let old_paint = paint.clone();
        let mut viewport = Viewport::new(&device, &mesh.to_triangles());
        viewport.set_paint(&device, &queue, Some(&paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        let base_before = read_texture_rgba(&device, &queue, &gpu.base, res);
        let surface_before = read_texture_rgba(&device, &queue, &gpu.surface, res);
        let emissive_before = read_texture_rgba(&device, &queue, &gpu.emissive, res);
        let index = (0..res_us * res_us)
            .find(|index| paint.coverage()[*index] != 0)
            .expect("covered texel");
        let uv = [
            (index as u32 % res) as f32 / res as f32 + 0.5 / res as f32,
            (index as u32 / res) as f32 / res as f32 + 0.5 / res as f32,
        ];
        let options = PaintStrokeOptions {
            channel: Channel::Base,
            layer: 0,
            color: [200, 40, 30],
            value: 1.0,
            radius: 0.12,
            hardness: 1.0,
            flow: 1.0,
            opacity: 1.0,
            erase: false,
            invert: false,
        };
        assert!(viewport.paint_dabs(&device, &queue, &options, &[PaintDab { uv, pressure: 1.0 }]));
        // Committing the stroke syncs only the dab rectangle. The CPU copy is
        // still the source for the UV preview and the committed layer bytes.
        paint
            .stroke(&options, &[PaintDab { uv, pressure: 1.0 }])
            .expect("cpu stroke");
        viewport.set_paint(&device, &queue, Some(&paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        assert!(!gpu.paint_live, "the committed state is no longer live");
        let pixel = gpu.pixel_layers.as_ref().expect("pixel layers");
        assert!(
            pixel.live_rects.iter().all(Option::is_none),
            "live dab bounds are cleared after the sync"
        );
        let committed_layer = &paint.layer(Channel::Base, 0).expect("base layer").pixels;
        assert!(
            pixel.uploaded_layers[0]
                .as_ref()
                .is_some_and(|uploaded| Arc::ptr_eq(uploaded, committed_layer)),
            "the committed layer is tracked as uploaded"
        );
        let expected_committed_layer = premultiply_layer(committed_layer, res_us);
        let layer_after = read_texture_layer_rgba(&device, &queue, &pixel.layers, res, 0);
        assert!(
            layer_after == expected_committed_layer,
            "the base layer texture holds the committed CPU layer"
        );
        let base_after = read_texture_rgba(&device, &queue, &gpu.base, res);
        let surface_after = read_texture_rgba(&device, &queue, &gpu.surface, res);
        let emissive_after = read_texture_rgba(&device, &queue, &gpu.emissive, res);
        let center = ((uv[1] * res as f32).floor() as usize * res_us
            + (uv[0] * res as f32).floor() as usize)
            * 4;
        assert_eq!(
            &base_after[center..center + 3],
            &[200, 40, 30],
            "the dab colour is in the committed base texture"
        );
        let pad = simp_core::paint::PADDING_PX as i32;
        let radius_px = options.radius * res as f32;
        let cx = uv[0] * res as f32;
        let cy = uv[1] * res as f32;
        let sx = ((cx - radius_px).floor() as i32 - pad).max(0) as usize;
        let sy = ((cy - radius_px).floor() as i32 - pad).max(0) as usize;
        let ex = ((cx + radius_px).ceil() as i32 + pad).min(res as i32 - 1) as usize;
        let ey = ((cy + radius_px).ceil() as i32 + pad).min(res as i32 - 1) as usize;
        let base_cpu = paint.base_rgba();
        let surface_cpu = paint.surface_rgba();
        let emissive_cpu = paint.composite(Channel::Emissive);
        for y in 0..res_us {
            for x in 0..res_us {
                let at = (y * res_us + x) * 4;
                let inside = (sx..=ex).contains(&x) && (sy..=ey).contains(&y);
                if !inside {
                    assert!(
                        base_after[at..at + 4] == base_before[at..at + 4]
                            && surface_after[at..at + 4] == surface_before[at..at + 4]
                            && emissive_after[at..at + 4] == emissive_before[at..at + 4],
                        "texel ({x}, {y}) outside the dab rectangle changed"
                    );
                } else if paint.coverage()[y * res_us + x] != 0 {
                    for (gpu_bytes, cpu_bytes) in [
                        (&base_after, &base_cpu),
                        (&surface_after, &surface_cpu),
                        (&emissive_after, &emissive_cpu),
                    ] {
                        for slot in 0..4 {
                            let diff =
                                i16::from(gpu_bytes[at + slot]) - i16::from(cpu_bytes[at + slot]);
                            assert!(
                                diff.abs() <= 2,
                                "covered texel ({x}, {y}) slot {slot}: GPU {} vs CPU {}",
                                gpu_bytes[at + slot],
                                cpu_bytes[at + slot]
                            );
                        }
                    }
                }
            }
        }

        // Cancelling a live dab reverts to the pre-stroke paint. The layer
        // bytes return to the old CPU copy, covered texels match the old CPU
        // composite within GPU tolerance, and texels outside the rectangle
        // keep their pre-stroke values exactly. Padding-ring texels use the
        // GPU shader approximation, not the CPU bleed.
        assert!(viewport.paint_dabs(&device, &queue, &options, &[PaintDab { uv, pressure: 1.0 }]));
        viewport.set_paint(&device, &queue, Some(&old_paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        let pixel = gpu.pixel_layers.as_ref().expect("pixel layers");
        assert!(!gpu.paint_live);
        assert!(!gpu.live_composite_full);
        assert!(pixel.live_rects.iter().all(Option::is_none));
        let expected_old_layer =
            premultiply_layer(&old_paint.layer(Channel::Base, 0).unwrap().pixels, res_us);
        let layer_reverted = read_texture_layer_rgba(&device, &queue, &pixel.layers, res, 0);
        assert!(
            layer_reverted == expected_old_layer,
            "cancel restores the old base layer bytes"
        );
        let base_reverted = read_texture_rgba(&device, &queue, &gpu.base, res);
        let surface_reverted = read_texture_rgba(&device, &queue, &gpu.surface, res);
        let emissive_reverted = read_texture_rgba(&device, &queue, &gpu.emissive, res);
        let old_base_cpu = old_paint.base_rgba();
        let old_surface_cpu = old_paint.surface_rgba();
        let old_emissive_cpu = old_paint.composite(Channel::Emissive);
        for y in 0..res_us {
            for x in 0..res_us {
                let at = (y * res_us + x) * 4;
                let inside = (sx..=ex).contains(&x) && (sy..=ey).contains(&y);
                if !inside {
                    assert!(
                        base_reverted[at..at + 4] == base_before[at..at + 4]
                            && surface_reverted[at..at + 4] == surface_before[at..at + 4]
                            && emissive_reverted[at..at + 4] == emissive_before[at..at + 4],
                        "cancel changed texel ({x}, {y}) outside the dab rectangle"
                    );
                } else if paint.coverage()[y * res_us + x] != 0 {
                    for (gpu_bytes, cpu_bytes) in [
                        (&base_reverted, &old_base_cpu),
                        (&surface_reverted, &old_surface_cpu),
                        (&emissive_reverted, &old_emissive_cpu),
                    ] {
                        for slot in 0..4 {
                            let diff =
                                i16::from(gpu_bytes[at + slot]) - i16::from(cpu_bytes[at + slot]);
                            assert!(
                                diff.abs() <= 2,
                                "cancel texel ({x}, {y}) slot {slot}: GPU {} vs CPU {}",
                                gpu_bytes[at + slot],
                                cpu_bytes[at + slot]
                            );
                        }
                    }
                }
            }
        }
        assert_eq!(
            &base_reverted[center..center + 3],
            &simp_core::paint::channel_default_rgb(Channel::Base),
            "the committed dab is gone after cancel"
        );
    }

    #[test]
    fn live_dab_commit_uploads_only_the_dab_rectangle() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let res = 128u32;
        let res_us = res as usize;
        let mut paint = Paint::unwrap(&mesh, res).expect("unwrap");
        let viewport = {
            let mut viewport = Viewport::new(&device, &mesh.to_triangles());
            viewport.set_paint(&device, &queue, Some(&paint));
            viewport
        };
        let covered: Vec<(usize, usize)> = (0..res_us * res_us)
            .filter(|index| paint.coverage()[*index] != 0)
            .map(|index| (index % res_us, index / res_us))
            .collect();
        let first = covered[0];
        let far = *covered
            .iter()
            .max_by_key(|(x, y)| x.abs_diff(first.0).max(y.abs_diff(first.1)))
            .expect("a far covered texel");
        let options = PaintStrokeOptions {
            channel: Channel::Base,
            layer: 0,
            color: [210, 50, 40],
            value: 1.0,
            radius: 0.05,
            hardness: 1.0,
            flow: 1.0,
            opacity: 1.0,
            erase: false,
            invert: false,
        };
        let pad = simp_core::paint::PADDING_PX as usize;
        let corner = (options.radius * res as f32).ceil() as usize + pad + 1;
        assert!(
            first.0.abs_diff(far.0).max(first.1.abs_diff(far.1)) > 2 * corner,
            "the two dabs must not overlap"
        );
        let uv_at =
            |(x, y): (usize, usize)| [(x as f32 + 0.5) / res as f32, (y as f32 + 0.5) / res as f32];
        let uv1 = uv_at(first);
        let uv2 = uv_at(far);
        let mut viewport = viewport;
        assert!(viewport.paint_dabs(
            &device,
            &queue,
            &options,
            &[PaintDab {
                uv: uv1,
                pressure: 1.0
            }]
        ));
        paint
            .stroke(
                &options,
                &[
                    PaintDab {
                        uv: uv1,
                        pressure: 1.0,
                    },
                    PaintDab {
                        uv: uv2,
                        pressure: 1.0,
                    },
                ],
            )
            .expect("cpu stroke");
        let cpu = premultiply_layer(&paint.layer(Channel::Base, 0).unwrap().pixels, res_us);
        let at1 = (first.1 * res_us + first.0) * 4;
        let at2 = (far.1 * res_us + far.0) * 4;
        assert_eq!(&cpu[at2..at2 + 3], &[210, 50, 40]);
        viewport.set_paint(&device, &queue, Some(&paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        let pixel = gpu.pixel_layers.as_ref().expect("pixel layers");
        let base = read_texture_rgba(&device, &queue, &gpu.base, res);
        assert_eq!(
            &base[at1..at1 + 3],
            &[210, 50, 40],
            "the live dab texel syncs from the CPU layer"
        );
        let default = simp_core::paint::channel_default_rgb(Channel::Base);
        assert_eq!(
            &base[at2..at2 + 3],
            &default,
            "a CPU change outside the live dab rectangle is not uploaded"
        );
        let gpu_layer = read_texture_layer_rgba(&device, &queue, &pixel.layers, res, 0);
        assert_eq!(
            &gpu_layer[at1..at1 + 4],
            &cpu[at1..at1 + 4],
            "the live dab texel is written into the GPU layer"
        );
        assert_eq!(
            &gpu_layer[at2..at2 + 4],
            &[0, 0, 0, 0],
            "the far CPU layer change is not uploaded to the GPU layer"
        );
        // A full re-upload shows the second dab, which proves the CPU layer
        // really changed there and the first sync skipped it on purpose.
        viewport.set_paint(&device, &queue, None);
        viewport.set_paint(&device, &queue, Some(&paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        let pixel = gpu.pixel_layers.as_ref().expect("pixel layers");
        let base = read_texture_rgba(&device, &queue, &gpu.base, res);
        assert_eq!(&base[at1..at1 + 3], &[210, 50, 40]);
        assert_eq!(&base[at2..at2 + 3], &[210, 50, 40]);
        assert_eq!(
            read_texture_layer_rgba(&device, &queue, &pixel.layers, res, 0),
            cpu,
            "the full upload contains both dabs"
        );
    }

    #[test]
    fn live_dab_falls_back_to_a_full_sync_when_another_layer_changed() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let res = 64u32;
        let res_us = res as usize;
        let mut paint = Paint::unwrap(&mesh, res).expect("unwrap");
        let index = (0..res_us * res_us)
            .find(|index| paint.coverage()[*index] != 0)
            .expect("covered texel");
        let uv = [
            (index as u32 % res) as f32 / res as f32 + 0.5 / res as f32,
            (index as u32 / res) as f32 / res as f32 + 0.5 / res as f32,
        ];
        let options = PaintStrokeOptions {
            channel: Channel::Base,
            layer: 0,
            color: [200, 40, 30],
            value: 1.0,
            radius: 0.12,
            hardness: 1.0,
            flow: 1.0,
            opacity: 1.0,
            erase: false,
            invert: false,
        };
        let mut viewport = Viewport::new(&device, &mesh.to_triangles());
        viewport.set_paint(&device, &queue, Some(&paint));
        assert!(viewport.paint_dabs(&device, &queue, &options, &[PaintDab { uv, pressure: 1.0 }]));
        paint
            .stroke(&options, &[PaintDab { uv, pressure: 1.0 }])
            .expect("cpu stroke");
        paint
            .fill(&simp_core::PaintFillOptions {
                channel: Channel::Base,
                layer: 1,
                color: [10, 200, 30],
                value: 1.0,
                erase: false,
                invert: false,
                uv: None,
            })
            .expect("second layer fill");
        viewport.set_paint(&device, &queue, Some(&paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        let pixel = gpu.pixel_layers.as_ref().expect("pixel layers");
        assert!(pixel.live_rects.iter().all(Option::is_none));
        assert_eq!(
            read_texture_rgba(&device, &queue, &gpu.base, res),
            paint.base_rgba(),
            "a change outside the live layer falls back to the full CPU composite"
        );
        assert_eq!(
            read_texture_layer_rgba(&device, &queue, &pixel.layers, res, 0),
            premultiply_layer(&paint.layer(Channel::Base, 0).unwrap().pixels, res_us)
        );
        assert_eq!(
            read_texture_layer_rgba(&device, &queue, &pixel.layers, res, 1),
            premultiply_layer(&paint.layer(Channel::Base, 1).unwrap().pixels, res_us)
        );
    }

    #[test]
    fn paint_metadata_matches_uses_shared_uv_and_coverage_version() {
        let mesh = simp_core::primitives::cube(1.0);
        let paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        let clone = paint.clone();
        assert!(paint.shares_uv(&clone));
        assert!(paint.shares_layout(&clone));
        assert_eq!(paint.coverage_version(), clone.coverage_version());
        assert!(paint_metadata_matches(&paint, &clone));

        let other = Paint::unwrap(&mesh, 64).expect("unwrap again");
        assert!(!paint.shares_uv(&other));
        assert!(!paint.shares_layout(&other));
        assert_ne!(paint.coverage_version(), other.coverage_version());
        assert!(
            !paint_metadata_matches(&paint, &other),
            "an unshared layout and new mask version refuse the live-region path"
        );
    }

    #[test]
    fn set_paint_tracks_the_coverage_version() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let res = 64u32;
        let paint = Paint::unwrap(&mesh, res).expect("unwrap");
        let coverage_bytes = |paint: &Paint| -> Vec<u8> {
            paint
                .coverage()
                .iter()
                .map(|value| if *value != 0 { 255 } else { 0 })
                .collect()
        };
        let mut viewport = Viewport::new(&device, &mesh.to_triangles());
        viewport.set_paint(&device, &queue, Some(&paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        assert_eq!(gpu.uploaded_coverage_version, paint.coverage_version());
        assert_eq!(
            gpu.uploaded_paint
                .as_ref()
                .expect("uploaded paint")
                .coverage_version(),
            paint.coverage_version()
        );
        assert_eq!(
            read_texture_r8(&device, &queue, &gpu.coverage, res),
            coverage_bytes(&paint)
        );

        // Adding a face changes the mask at the same resolution and size.
        let mut polys = mesh.to_polys();
        let extra = simp_core::primitives::plane(1.0, 1);
        let first = polys.positions.len() as u32;
        for position in extra.positions() {
            polys.positions.push(position + Vec3::new(2.0, 0.0, 0.0));
        }
        for index in 0..extra.face_count() {
            let face = simp_core::FaceId::new(index as u32);
            polys.faces.push(
                extra
                    .face_verts(face)
                    .iter()
                    .map(|vert| vert.raw() + first)
                    .collect(),
            );
        }
        let combined =
            simp_core::Mesh::from_polygons(polys.positions, polys.faces).expect("combined mesh");
        let mut grown = paint.clone();
        grown
            .append_faces(&combined, mesh.face_count())
            .expect("append faces");
        assert_ne!(grown.coverage_version(), paint.coverage_version());
        assert_ne!(grown.coverage(), paint.coverage());
        viewport.set_paint(&device, &queue, Some(&grown));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        assert_eq!(gpu.uploaded_coverage_version, grown.coverage_version());
        assert_eq!(
            read_texture_r8(&device, &queue, &gpu.coverage, res),
            coverage_bytes(&grown),
            "the version change uploads the new coverage mask"
        );
    }

    #[test]
    fn live_dab_falls_back_to_full_sync_on_metadata_or_full_composite() {
        let _gpu = crate::gpu_test_guard();
        let Some((device, queue)) = headless_device() else {
            eprintln!("skipped: no wgpu adapter");
            return;
        };
        let mesh = simp_core::primitives::cube(1.0);
        let res = 64u32;
        let res_us = res as usize;
        let mut paint = Paint::unwrap(&mesh, res).expect("unwrap");
        let index = (0..res_us * res_us)
            .find(|index| paint.coverage()[*index] != 0)
            .expect("covered texel");
        let uv = [
            (index as u32 % res) as f32 / res as f32 + 0.5 / res as f32,
            (index as u32 / res) as f32 / res as f32 + 0.5 / res as f32,
        ];
        let options = PaintStrokeOptions {
            channel: Channel::Base,
            layer: 0,
            color: [200, 40, 30],
            value: 1.0,
            radius: 0.12,
            hardness: 1.0,
            flow: 1.0,
            opacity: 1.0,
            erase: false,
            invert: false,
        };
        let mut viewport = Viewport::new(&device, &mesh.to_triangles());
        viewport.set_paint(&device, &queue, Some(&paint));

        // A layer metadata change takes the full path even when the only pixel
        // change is inside the live dab rectangle.
        assert!(viewport.paint_dabs(&device, &queue, &options, &[PaintDab { uv, pressure: 1.0 }]));
        paint
            .stroke(&options, &[PaintDab { uv, pressure: 1.0 }])
            .expect("cpu stroke");
        paint
            .set_layer(Channel::Base, 0, None, None, Some(0.5))
            .expect("layer opacity");
        viewport.set_paint(&device, &queue, Some(&paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        let pixel = gpu.pixel_layers.as_ref().expect("pixel layers");
        assert!(pixel.live_rects.iter().all(Option::is_none));
        assert!(!gpu.paint_live && !gpu.live_composite_full);
        assert_eq!(
            read_texture_rgba(&device, &queue, &gpu.base, res),
            paint.base_rgba(),
            "a metadata change falls back to the full CPU composite"
        );
        assert_eq!(
            read_texture_layer_rgba(&device, &queue, &pixel.layers, res, 0),
            premultiply_layer(&paint.layer(Channel::Base, 0).unwrap().pixels, res_us)
        );

        // A full GPU composite (`update_paint_composite`) must also force the
        // full path, even when the metadata and layers match `uploaded_paint`.
        assert!(viewport.paint_dabs(&device, &queue, &options, &[PaintDab { uv, pressure: 1.0 }]));
        paint
            .stroke(&options, &[PaintDab { uv, pressure: 1.0 }])
            .expect("cpu stroke");
        assert!(viewport.update_paint_composite(&device, &queue, &paint));
        {
            let pipeline = &viewport.composite_pipeline;
            let gpu = viewport.paint_gpu.as_mut().expect("paint gpu");
            assert!(gpu.live_composite_full);
            assert!(paint_metadata_matches(
                gpu.uploaded_paint.as_ref().unwrap(),
                &paint
            ));
            assert!(
                gpu.pixel_layers.as_ref().unwrap().live_rects[0].is_some(),
                "the live dab rectangle is still tracked"
            );
            assert!(
                !sync_live_pixel_region(&device, &queue, pipeline, gpu, &paint),
                "the rectangle sync refuses a full-composite live pass"
            );
        }
        viewport.set_paint(&device, &queue, Some(&paint));
        let gpu = viewport.paint_gpu.as_ref().expect("paint gpu");
        let pixel = gpu.pixel_layers.as_ref().expect("pixel layers");
        assert!(pixel.live_rects.iter().all(Option::is_none));
        assert!(!gpu.paint_live && !gpu.live_composite_full);
        assert_eq!(
            read_texture_rgba(&device, &queue, &gpu.base, res),
            paint.base_rgba(),
            "a live full composite release restores the exact CPU composite"
        );
        assert_eq!(
            read_texture_layer_rgba(&device, &queue, &pixel.layers, res, 0),
            premultiply_layer(&paint.layer(Channel::Base, 0).unwrap().pixels, res_us)
        );
    }
}
