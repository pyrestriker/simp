//! Imposter card renderer: draws the card with the shipped `impostor.wgsl`
//! shader, and draws the mesh and hair with the same lighting terms for the
//! `simp check --card` diff and the export preview.

use std::future::Future;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use glam::camera::rh::{proj::directx::orthographic, view::look_at_mat4};
use simp_core::card::{
    CARD_AMBIENT, CARD_DIFFUSE, CARD_LIGHT, CARD_SHININESS, CARD_SPECULAR, CardBake, IMPOSTOR_WGSL,
    PARALLAX_MAX,
};
use simp_core::{BakedGeometry, MESH_BASE_COLOR, TriMesh, srgb_to_linear};
use wgpu::util::DeviceExt;

const CARD_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Size in pixels of one fixed card diff render.
pub const CARD_CHECK_SIZE: u32 = 256;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct CardGlobals {
    view_proj: [[f32; 4]; 4],
    center_radius: [f32; 4],
    view_dir: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    light: [f32; 4],
    grid: [f32; 4],
    shade: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct MeshGlobals {
    view_proj: [[f32; 4]; 4],
    color: [f32; 4],
    light: [f32; 4],
    view_dir: [f32; 4],
    shade: [f32; 4],
    flags: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct MeshVertex {
    pos: [f32; 3],
    normal: [f32; 3],
}

/// Which way the card is seen and which light relights it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardView {
    /// Unit direction from the bounding sphere centre toward the camera.
    pub dir: Vec3,
    /// Unit direction to the light.
    pub light: Vec3,
    pub intensity: f32,
}

impl CardView {
    pub fn new(dir: Vec3) -> Self {
        let dir = if dir.length_squared() > 1e-10 {
            dir.normalize()
        } else {
            Vec3::Z
        };
        Self {
            dir,
            light: CARD_LIGHT.normalize(),
            intensity: 1.0,
        }
    }
}

/// Pair of atlas textures left on the GPU, bound by every card draw.
pub struct CardTextures {
    _albedo: wgpu::Texture,
    _normal_depth: wgpu::Texture,
    albedo_view: wgpu::TextureView,
    normal_depth_view: wgpu::TextureView,
}

/// Card GPU pipelines, compiled from the shipped `impostor.wgsl` shader and
/// the reference mesh shader.
pub struct CardRenderer {
    card_pipeline: wgpu::RenderPipeline,
    mesh_pipeline: wgpu::RenderPipeline,
    card_layout: wgpu::BindGroupLayout,
    mesh_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

impl CardRenderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let card_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("impostor card shader"),
            source: wgpu::ShaderSource::Wgsl(IMPOSTOR_WGSL.into()),
        });
        let mesh_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("impostor card reference shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("card_mesh.wgsl").into()),
        });
        let card_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("impostor card layout"),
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
        });
        let mesh_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("impostor reference mesh layout"),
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
        });
        let card_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("impostor card pipeline layout"),
            bind_group_layouts: &[Some(&card_layout)],
            immediate_size: 0,
        });
        let mesh_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("impostor reference mesh pipeline layout"),
            bind_group_layouts: &[Some(&mesh_layout)],
            immediate_size: 0,
        });
        let target = Some(wgpu::ColorTargetState {
            format: CARD_FORMAT,
            blend: Some(wgpu::BlendState::REPLACE),
            write_mask: wgpu::ColorWrites::ALL,
        });
        let depth = Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        });
        let card_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("impostor card pipeline"),
            layout: Some(&card_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &card_shader,
                entry_point: Some("vs_card"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: depth.clone(),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &card_shader,
                entry_point: Some("fs_card"),
                compilation_options: Default::default(),
                targets: std::slice::from_ref(&target),
            }),
            multiview_mask: None,
            cache: None,
        });
        let vertex_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        let mesh_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("impostor reference mesh pipeline"),
            layout: Some(&mesh_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &mesh_shader,
                entry_point: Some("vs_mesh"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<MeshVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &vertex_attrs,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: depth,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &mesh_shader,
                entry_point: Some("fs_mesh"),
                compilation_options: Default::default(),
                targets: &[target],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("impostor card sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            card_pipeline,
            mesh_pipeline,
            card_layout,
            mesh_layout,
            sampler,
        }
    }

    /// Upload one baked atlas pair to the GPU for repeated card draws.
    pub fn upload_card(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        card: &CardBake,
    ) -> CardTextures {
        let albedo = upload_texture(
            device,
            queue,
            "impostor albedo",
            card.width as u32,
            card.height as u32,
            CARD_FORMAT,
            &card.albedo,
        );
        let normal_depth = upload_texture(
            device,
            queue,
            "impostor normal_depth",
            card.width as u32,
            card.height as u32,
            wgpu::TextureFormat::Rgba8Unorm,
            &card.normal_depth,
        );
        let albedo_view = albedo.create_view(&wgpu::TextureViewDescriptor::default());
        let normal_depth_view = normal_depth.create_view(&wgpu::TextureViewDescriptor::default());
        CardTextures {
            _albedo: albedo,
            _normal_depth: normal_depth,
            albedo_view,
            normal_depth_view,
        }
    }

    /// Draw the card with the shipped shader from one view. Returns RGBA8 sRGB
    /// pixels with transparent background.
    pub fn draw_card(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        textures: &CardTextures,
        card: &CardBake,
        view: &CardView,
        size: [u32; 2],
    ) -> Vec<u8> {
        let width = size[0].max(1);
        let height = size[1].max(1);
        let (view_proj, right, up, _) =
            ortho_frame(Vec3::from_array(card.center), card.radius, view.dir);
        let globals = CardGlobals {
            view_proj: view_proj.to_cols_array_2d(),
            center_radius: [card.center[0], card.center[1], card.center[2], card.radius],
            view_dir: [view.dir.x, view.dir.y, view.dir.z, 0.0],
            right: [right.x, right.y, right.z, 0.0],
            up: [up.x, up.y, up.z, 0.0],
            light: [view.light.x, view.light.y, view.light.z, view.intensity],
            grid: [
                card.azimuth_views as f32,
                card.elevation_views as f32,
                card.cell as f32,
                card.flags() as f32,
            ],
            shade: [PARALLAX_MAX, CARD_AMBIENT, CARD_DIFFUSE, CARD_SPECULAR],
        };
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("impostor card globals"),
            contents: bytemuck::bytes_of(&globals),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("impostor card bind group"),
            layout: &self.card_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&textures.albedo_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&textures.normal_depth_view),
                },
            ],
        });
        let (color, color_view, depth_view) = targets(device, width, height, "impostor card");
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("impostor card encoder"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("impostor card pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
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
            pass.set_pipeline(&self.card_pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.draw(0..6, 0..1);
        }
        queue.submit([encoder.finish()]);
        read_rgba(device, queue, &color, width, height)
    }

    /// Draw the mesh and hair with the reference shading for the same view.
    /// Returns RGBA8 sRGB pixels with transparent background.
    pub fn draw_reference(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        baked: &BakedGeometry,
        hair_color: [u8; 3],
        view: &CardView,
        size: [u32; 2],
    ) -> Vec<u8> {
        let width = size[0].max(1);
        let height = size[1].max(1);
        let (center, radius) = baked_sphere(baked);
        let (view_proj, _right, _up, _) = ortho_frame(center, radius, view.dir);
        let (color, color_view, depth_view) = targets(device, width, height, "impostor reference");
        let mesh_buffers = vertex_buffers(device, &baked.mesh);
        let hair_buffers = vertex_buffers(device, &baked.hair);
        let hair_linear = [
            srgb_to_linear(hair_color[0] as f32 / 255.0),
            srgb_to_linear(hair_color[1] as f32 / 255.0),
            srgb_to_linear(hair_color[2] as f32 / 255.0),
        ];
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("impostor reference encoder"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("impostor reference pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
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
            pass.set_pipeline(&self.mesh_pipeline);
            for (buffers, color, double_sided) in [
                (&mesh_buffers, MESH_BASE_COLOR, 0.0f32),
                (&hair_buffers, hair_linear, 1.0f32),
            ] {
                let Some((vertices, indices, count)) = buffers else {
                    continue;
                };
                let globals = MeshGlobals {
                    view_proj: view_proj.to_cols_array_2d(),
                    color: [color[0], color[1], color[2], 1.0],
                    light: [view.light.x, view.light.y, view.light.z, view.intensity],
                    view_dir: [view.dir.x, view.dir.y, view.dir.z, 0.0],
                    shade: [CARD_AMBIENT, CARD_DIFFUSE, CARD_SPECULAR, CARD_SHININESS],
                    flags: [double_sided, 0.0, 0.0, 0.0],
                };
                let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("impostor reference globals"),
                    contents: bytemuck::bytes_of(&globals),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
                let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("impostor reference bind group"),
                    layout: &self.mesh_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    }],
                });
                pass.set_bind_group(0, &bind_group, &[]);
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..*count, 0, 0..1);
            }
        }
        queue.submit([encoder.finish()]);
        read_rgba(device, queue, &color, width, height)
    }
}

/// Request a GPU device for a headless card check, like `simp shot` does.
pub fn request_device() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::default();
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        .map_err(|error| format!("no GPU adapter for the card check: {error}"))?;
    block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("simp card device"),
        ..Default::default()
    }))
    .map_err(|error| format!("cannot create GPU device for the card check: {error}"))
}

/// One template draw with a new renderer, for tests and one-off previews.
pub fn render_card(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    card: &CardBake,
    view: &CardView,
    size: [u32; 2],
) -> Vec<u8> {
    let renderer = CardRenderer::new(device);
    let textures = renderer.upload_card(device, queue, card);
    renderer.draw_card(device, queue, &textures, card, view, size)
}

fn upload_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    pixels: &[u8],
) -> wgpu::Texture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    texture
}

fn ortho_frame(center: Vec3, radius: f32, dir: Vec3) -> (glam::Mat4, Vec3, Vec3, glam::Mat4) {
    let dir = if dir.length_squared() > 1e-10 {
        dir.normalize()
    } else {
        Vec3::Z
    };
    let (right, up) = simp_core::card::card_basis(dir);
    let eye = center + dir * (radius * 3.0).max(1.0);
    let up_hint = if dir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
    let view = look_at_mat4(eye, center, up_hint);
    let near = (radius * 1.5).max(0.01);
    let far = radius * 10.0 + 1.0;
    let proj = orthographic(-radius, radius, -radius, radius, near, far);
    (proj * view, right, up, view)
}

fn baked_sphere(baked: &BakedGeometry) -> (Vec3, f32) {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for tri in [&baked.mesh, &baked.hair] {
        for position in &tri.positions {
            let point = Vec3::from_array(*position);
            min = min.min(point);
            max = max.max(point);
        }
    }
    let center = (min + max) * 0.5;
    let mut radius = 0.0f32;
    for tri in [&baked.mesh, &baked.hair] {
        for position in &tri.positions {
            radius = radius.max(Vec3::from_array(*position).distance(center));
        }
    }
    (center, radius.max(1e-3))
}

fn vertex_buffers(
    device: &wgpu::Device,
    tri: &TriMesh,
) -> Option<(wgpu::Buffer, wgpu::Buffer, u32)> {
    let count = tri.indices.len() as u32;
    if count == 0 {
        return None;
    }
    let mut vertices = Vec::with_capacity(tri.positions.len());
    for index in 0..tri.positions.len() {
        let normal = tri.normals.get(index).copied().unwrap_or([0.0, 1.0, 0.0]);
        vertices.push(MeshVertex {
            pos: tri.positions[index],
            normal,
        });
    }
    let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("impostor reference vertices"),
        contents: bytemuck::cast_slice(&vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("impostor reference indices"),
        contents: bytemuck::cast_slice(&tri.indices),
        usage: wgpu::BufferUsages::INDEX,
    });
    Some((vertex_buffer, index_buffer, count))
}

fn targets(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    label: &str,
) -> (wgpu::Texture, wgpu::TextureView, wgpu::TextureView) {
    let extent = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let color = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: CARD_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let depth = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("impostor card depth"),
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

fn read_rgba(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let unpadded = width as usize * 4;
    let padded = unpadded.div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("impostor card readback"),
        size: (padded * height as usize) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("impostor card readback"),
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
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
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
    rx.recv()
        .expect("card readback callback")
        .expect("card readback map");
    let view = slice.get_mapped_range().expect("card readback view");
    let mut out = Vec::with_capacity(unpadded * height as usize);
    for row in view.chunks_exact(padded) {
        out.extend_from_slice(&row[..unpadded]);
    }
    drop(view);
    buffer.unmap();
    out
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

#[cfg(test)]
mod tests {
    use super::*;
    use simp_core::card::{CardSettings, Coverage, bake as bake_card};
    use simp_core::mesh::primitives;

    #[test]
    fn card_shader_draws_the_quick_card_and_rejects_empty_views() {
        let _gpu = crate::gpu_test_guard();
        let Ok((device, queue)) = request_device() else {
            return;
        };
        let mesh = primitives::cube(1.0);
        let card = bake_card(&mesh, &simp_core::Hair::default(), CardSettings::quick())
            .expect("quick card");
        let view = CardView::new(Vec3::Z);
        let pixels = render_card(&device, &queue, &card, &view, [64, 64]);
        assert_eq!(pixels.len(), 64 * 64 * 4);
        let covered = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] > 127)
            .count();
        assert!(covered > 400, "card covers {covered} pixels");
        let center = (32 * 64 + 32) * 4;
        assert_eq!(pixels[center + 3], 255);
        // A view from behind the quick card still samples its only cell and
        // keeps the same silhouette.
        let back = CardView::new(-Vec3::Z);
        let behind = render_card(&device, &queue, &card, &back, [64, 64]);
        let covered_behind = behind
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] > 127)
            .count();
        assert_eq!(covered_behind, covered);
    }

    #[test]
    fn card_shader_matches_the_mesh_at_check_directions() {
        let _gpu = crate::gpu_test_guard();
        let Ok((device, queue)) = request_device() else {
            return;
        };
        let renderer = CardRenderer::new(&device);
        let mut shifted = primitives::cube(1.0);
        shifted.translate(Vec3::new(2.5, -1.25, 0.75));
        for (label, mesh) in [("origin", primitives::cube(1.0)), ("off-origin", shifted)] {
            let hair = simp_core::Hair::default();
            let baked = simp_core::bake::bake(&mesh, &hair).expect("baked");
            for coverage in [Coverage::Hemi, Coverage::Full] {
                let settings = CardSettings {
                    coverage,
                    ..CardSettings::default()
                };
                let card = bake_card(&mesh, &hair, settings).expect("card");
                let textures = renderer.upload_card(&device, &queue, &card);
                let size = [CARD_CHECK_SIZE; 2];
                for dir in simp_core::card::check_directions(coverage) {
                    let view = CardView::new(dir);
                    let card_px =
                        renderer.draw_card(&device, &queue, &textures, &card, &view, size);
                    let mesh_px = renderer.draw_reference(
                        &device,
                        &queue,
                        &baked,
                        hair.settings().color,
                        &view,
                        size,
                    );
                    let mut total = 0.0f64;
                    let mut count = 0usize;
                    let mut high = 0usize;
                    let mut pixels = 0usize;
                    for (a, b) in card_px
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .zip(mesh_px.as_chunks::<4>().0.iter())
                    {
                        let mut worst = 0i32;
                        for channel in 0..3 {
                            let diff = (a[channel] as i32 - b[channel] as i32).abs();
                            total += diff as f64;
                            count += 1;
                            worst = worst.max(diff);
                        }
                        if worst > 32 {
                            high += 1;
                        }
                        pixels += 1;
                    }
                    let mean = total / count as f64;
                    let high_fraction = high as f64 / pixels as f64;
                    assert!(
                        mean < 4.0,
                        "{label} {} card mean pixel difference {mean:.2}/255 vs the mesh",
                        coverage.name()
                    );
                    assert!(
                        high_fraction < 0.015,
                        "{label} {} {:.2}% of pixels differ by more than 32",
                        coverage.name(),
                        high_fraction * 100.0
                    );
                }
            }
        }
    }
}
