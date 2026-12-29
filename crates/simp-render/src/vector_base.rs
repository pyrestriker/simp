//! Prototype GPU evaluator for the Vector paint Base channel.
//!
//! Shape records, polygon points, gradient fill records and stops and per-tile
//! shape index lists live in data textures. A fullscreen pass mirrors the CPU
//! reference in `simp_core::paint`: the same 4x4 subsample grid, solid and
//! gradient fills, layer blending and 4 px island padding. Paint the shader
//! cannot represent (another mode, a tile over the shape cap, malformed stops)
//! returns `false`, so the caller keeps the CPU composite.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use simp_core::Paint;
use simp_core::paint::vector::MAX_GRADIENT_STOPS;
use simp_core::paint::{Channel, Fill, GradientStop, LAYER_COUNT, ShapeKind, channel_default_rgb};

use crate::viewport::blend_code;

/// Width of every data texture; the height grows with the element count.
pub(crate) const DATA_WIDTH: u32 = 256;
/// Texel edge of one shape tile; must match `VECTOR_TILE` in simp-core and
/// `TILE` in `vector_base.wgsl`.
const TILE: u32 = 16;
/// Most shapes one tile can hold before the shader falls back to the CPU. The
/// Cthulhu timeline's worst Base tile holds 36 shapes.
const MAX_TILE_SHAPES: usize = 64;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct VectorBaseGlobals {
    // x = resolution, y = tile grid side, z = tile shape cap, w = unused.
    resolution: [f32; 4],
    // Base default colour in sRGB bytes.
    default_rgb: [f32; 4],
    // Per layer: x = opacity, y = blend code, z = opaque solid flag.
    layers: [[f32; 4]; 4],
}

struct BaseCpuData {
    shapes: Vec<[f32; 4]>,
    points: Vec<[f32; 4]>,
    /// Two texels per shape: `[fill kind, g0, g1, g2]`, `[g3, stop offset,
    /// stop count, 0]`. Kind 0 is a solid fill (colour in the shape record), 1
    /// linear (from x/y, to x/y) and 2 radial (centre x/y, radius).
    fills: Vec<[f32; 4]>,
    /// One texel per gradient stop: `[at, r, g, b]` in sRGB bytes.
    stops: Vec<[f32; 4]>,
    tile_counts: Vec<u32>,
    tile_lists: Vec<u32>,
    globals: VectorBaseGlobals,
}

/// Sizes of the shader's Base data for one Vector paint state.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct VectorBaseStats {
    pub shapes: usize,
    pub points: usize,
    pub gradients: usize,
    pub stops: usize,
    pub tiles: usize,
    pub tile_list_entries: usize,
    pub max_tile_shapes: usize,
    /// GPU bytes for the shape, point, fill and stop data textures, chart
    /// sample mask and uniform.
    pub data_bytes: usize,
    /// GPU bytes for the two bleed scratch textures.
    pub scratch_bytes: usize,
}

/// Append gradient stops to the stop table and return the first stop index.
/// Malformed stops return `None` so the caller falls back to the CPU.
fn push_stops(out: &mut Vec<[f32; 4]>, stops: &[GradientStop]) -> Option<usize> {
    if !(2..=MAX_GRADIENT_STOPS).contains(&stops.len()) {
        return None;
    }
    let first = out.len();
    let mut previous = -1.0f32;
    for stop in stops {
        if !stop.at.is_finite() || !(0.0..=1.0).contains(&stop.at) || stop.at <= previous {
            return None;
        }
        previous = stop.at;
        let rgb = stop.value.rgb();
        out.push([
            stop.at,
            f32::from(rgb[0]),
            f32::from(rgb[1]),
            f32::from(rgb[2]),
        ]);
    }
    Some(first)
}

/// Pair a shape record into four RGBA32F texels and bin it into the 16 px
/// tiles its bounds touch, with the same pixel range as the CPU tile lists.
/// Solid fills keep their colour in the shape record; gradients get a two-texel
/// fill record and a slice of the stop table.
fn build_base_data(paint: &Paint) -> Option<BaseCpuData> {
    if !paint.is_unwrapped_vector() {
        return None;
    }
    let res = paint.resolution();
    let vector = paint.vector_source();
    let grid = res.div_ceil(TILE) as usize;
    let mut shapes: Vec<[f32; 4]> = Vec::new();
    let mut points: Vec<[f32; 4]> = Vec::new();
    let mut fills: Vec<[f32; 4]> = Vec::new();
    let mut stops: Vec<[f32; 4]> = Vec::new();
    let mut layers = [[0.0f32; 4]; 4];
    let mut tiles: Vec<Vec<u32>> = vec![Vec::new(); grid * grid];
    let res_f = res as f32;
    let last = res.saturating_sub(1) as i64;
    for (layer_index, entry) in layers.iter_mut().enumerate().take(LAYER_COUNT) {
        let layer = paint.layer(Channel::Base, layer_index)?;
        entry[0] = layer.opacity;
        entry[1] = blend_code(layer.blend);
        let record = vector.layer(Channel::Base, layer_index)?;
        let opaque = record.shapes.iter().all(|shape| {
            shape.opacity <= 0.0 || (shape.opacity >= 1.0 && matches!(shape.fill, Fill::Solid(_)))
        });
        entry[2] = if opaque { 1.0 } else { 0.0 };
        for shape in &record.shapes {
            if shape.opacity <= 0.0 {
                continue;
            }
            let bounds = shape.kind.bounds();
            if bounds.iter().any(|value| !value.is_finite()) {
                return None;
            }
            let (kind, p0, p1, cx, cy, sin, cos) = match &shape.kind {
                ShapeKind::Circle { center, radius } => {
                    (0.0, *radius, 0.0, center[0], center[1], 0.0, 1.0)
                }
                ShapeKind::Ellipse {
                    center,
                    radii,
                    rotation,
                } => {
                    let (sin, cos) = rotation.sin_cos();
                    (1.0, radii[0], radii[1], center[0], center[1], sin, cos)
                }
                ShapeKind::Rect {
                    center,
                    half_size,
                    rotation,
                } => {
                    let (sin, cos) = rotation.sin_cos();
                    (
                        2.0,
                        half_size[0],
                        half_size[1],
                        center[0],
                        center[1],
                        sin,
                        cos,
                    )
                }
                ShapeKind::Polygon { points: poly } => {
                    let offset = points.len();
                    points.extend(poly.iter().map(|point| [point[0], point[1], 0.0, 0.0]));
                    (3.0, offset as f32, poly.len() as f32, 0.0, 0.0, 0.0, 0.0)
                }
            };
            let shape_index = (shapes.len() / 4) as u32;
            let (rgb, fill_record) = match &shape.fill {
                Fill::Solid(value) => (value.rgb(), [[0.0f32; 4], [0.0f32; 4]]),
                Fill::Linear {
                    from,
                    to,
                    stops: list,
                } => {
                    if !from.iter().chain(to.iter()).all(|value| value.is_finite()) {
                        return None;
                    }
                    let offset = push_stops(&mut stops, list)?;
                    (
                        [0, 0, 0],
                        [
                            [1.0, from[0], from[1], to[0]],
                            [to[1], offset as f32, list.len() as f32, 0.0],
                        ],
                    )
                }
                Fill::Radial {
                    center,
                    radius,
                    stops: list,
                } => {
                    if !center.iter().all(|value| value.is_finite())
                        || !radius.is_finite()
                        || *radius <= 0.0
                    {
                        return None;
                    }
                    let offset = push_stops(&mut stops, list)?;
                    (
                        [0, 0, 0],
                        [
                            [2.0, center[0], center[1], *radius],
                            [0.0, offset as f32, list.len() as f32, 0.0],
                        ],
                    )
                }
            };
            shapes.push([kind, layer_index as f32, shape.opacity, p0]);
            shapes.push([cx, cy, sin, cos]);
            shapes.push([p1, bounds[0], bounds[1], bounds[2]]);
            shapes.push([
                bounds[3],
                f32::from(rgb[0]),
                f32::from(rgb[1]),
                f32::from(rgb[2]),
            ]);
            fills.extend_from_slice(&fill_record);
            let pixel = |value: f32| (value * res_f).floor() as i64;
            let min_x =
                (pixel(bounds[0]).saturating_sub(1)).clamp(0, last) as usize / TILE as usize;
            let max_x =
                (pixel(bounds[2]).saturating_add(1)).clamp(0, last) as usize / TILE as usize;
            let min_y =
                (pixel(bounds[1]).saturating_sub(1)).clamp(0, last) as usize / TILE as usize;
            let max_y =
                (pixel(bounds[3]).saturating_add(1)).clamp(0, last) as usize / TILE as usize;
            for ty in min_y..=max_y {
                for tx in min_x..=max_x {
                    tiles[ty * grid + tx].push(shape_index);
                }
            }
        }
    }
    let mut tile_counts = vec![0u32; grid * grid];
    let mut tile_lists = vec![0u32; grid * grid * MAX_TILE_SHAPES];
    for (tile_index, list) in tiles.iter().enumerate() {
        if list.len() > MAX_TILE_SHAPES {
            return None;
        }
        tile_counts[tile_index] = list.len() as u32;
        for (slot, &shape_index) in list.iter().enumerate() {
            tile_lists[tile_index * MAX_TILE_SHAPES + slot] = shape_index;
        }
    }
    let default = channel_default_rgb(Channel::Base);
    let globals = VectorBaseGlobals {
        resolution: [res as f32, grid as f32, MAX_TILE_SHAPES as f32, 0.0],
        default_rgb: [
            f32::from(default[0]),
            f32::from(default[1]),
            f32::from(default[2]),
            0.0,
        ],
        layers,
    };
    Some(BaseCpuData {
        shapes,
        points,
        fills,
        stops,
        tile_counts,
        tile_lists,
        globals,
    })
}

/// Sizes of the shader data for one paint state, or `None` when the shader
/// cannot represent it and would fall back to the CPU composite.
#[cfg(test)]
pub(crate) fn stats(paint: &Paint) -> Option<VectorBaseStats> {
    let data = build_base_data(paint)?;
    let res = paint.resolution() as usize;
    let padded_bytes = |len: usize, texel: usize| -> usize {
        let rows = (len as u32).div_ceil(DATA_WIDTH).max(1) as usize;
        rows * DATA_WIDTH as usize * texel
    };
    let gradients = data
        .fills
        .iter()
        .step_by(2)
        .filter(|texel| texel[0] != 0.0)
        .count();
    let data_bytes = padded_bytes(data.shapes.len(), 16)
        + padded_bytes(data.points.len(), 16)
        + padded_bytes(data.fills.len(), 16)
        + padded_bytes(data.stops.len(), 16)
        + padded_bytes(data.tile_counts.len(), 4)
        + padded_bytes(data.tile_lists.len(), 4)
        + res * res * 4
        + std::mem::size_of::<VectorBaseGlobals>();
    Some(VectorBaseStats {
        shapes: data.shapes.len() / 4,
        points: data.points.len(),
        gradients,
        stops: data.stops.len(),
        tiles: data.tile_counts.len(),
        tile_list_entries: data.tile_lists.len(),
        max_tile_shapes: data.tile_counts.iter().copied().max().unwrap_or(0) as usize,
        data_bytes,
        scratch_bytes: res * res * 4 * 2,
    })
}

struct Scratch {
    resolution: u32,
    a: wgpu::Texture,
    a_view: wgpu::TextureView,
    /// Holds the second ping-pong texture alive; the render passes use
    /// `b_view` and the final pass copies `a` to the target.
    _b: wgpu::Texture,
    b_view: wgpu::TextureView,
    bleed_from_a: wgpu::BindGroup,
    bleed_from_b: wgpu::BindGroup,
    samples: wgpu::Texture,
    samples_view: wgpu::TextureView,
    uploaded_samples: Option<Arc<Vec<u16>>>,
}

/// GPU resources and pipelines for the Vector Base shader. Scratch textures,
/// the chart sample mask and the 18-slice replacement live as long as the
/// paint resolution stays the same.
pub(crate) struct VectorBaseShader {
    composite_layout: wgpu::BindGroupLayout,
    bleed_layout: wgpu::BindGroupLayout,
    composite_pipeline: wgpu::RenderPipeline,
    bleed_pipeline: wgpu::RenderPipeline,
    bleed_final_pipeline: wgpu::RenderPipeline,
    scratch: Option<Scratch>,
    /// True when the last Base upload used this shader instead of the CPU.
    pub(crate) last_used: bool,
}

fn texture_2d(
    device: &wgpu::Device,
    label: &str,
    size: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn fullscreen_attachment(view: &wgpu::TextureView) -> Option<wgpu::RenderPassColorAttachment<'_>> {
    Some(wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            store: wgpu::StoreOp::Store,
        },
    })
}

fn data_texture_f32(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    texels: &[[f32; 4]],
    max_dim: u32,
) -> Option<wgpu::Texture> {
    let height = (texels.len() as u32).div_ceil(DATA_WIDTH).max(1);
    if height > max_dim {
        return None;
    }
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: DATA_WIDTH,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let count = DATA_WIDTH as usize * height as usize;
    let mut data = Vec::with_capacity(count);
    data.extend_from_slice(texels);
    data.resize(count, [0.0; 4]);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(&data),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(DATA_WIDTH * 16),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width: DATA_WIDTH,
            height,
            depth_or_array_layers: 1,
        },
    );
    Some(texture)
}

fn data_texture_u32(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    texels: &[u32],
    max_dim: u32,
) -> Option<wgpu::Texture> {
    let height = (texels.len() as u32).div_ceil(DATA_WIDTH).max(1);
    if height > max_dim {
        return None;
    }
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: DATA_WIDTH,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R32Uint,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let count = DATA_WIDTH as usize * height as usize;
    let mut data = Vec::with_capacity(count);
    data.extend_from_slice(texels);
    data.resize(count, 0);
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytemuck::cast_slice(&data),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(DATA_WIDTH * 4),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width: DATA_WIDTH,
            height,
            depth_or_array_layers: 1,
        },
    );
    Some(texture)
}

fn upload_samples(queue: &wgpu::Queue, texture: &wgpu::Texture, res: u32, samples: &[u16]) {
    let row_bytes = res as usize * 4;
    let padded = row_bytes.div_ceil(256) * 256;
    let mut bytes = vec![0u8; padded * res as usize];
    for y in 0..res as usize {
        let row = &mut bytes[y * padded..y * padded + row_bytes];
        for x in 0..res as usize {
            let mask = u32::from(samples[y * res as usize + x]).to_le_bytes();
            row[x * 4..x * 4 + 4].copy_from_slice(&mask);
        }
    }
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(padded as u32),
            rows_per_image: Some(res),
        },
        wgpu::Extent3d {
            width: res,
            height: res,
            depth_or_array_layers: 1,
        },
    );
}

impl Scratch {
    fn new(device: &wgpu::Device, bleed_layout: &wgpu::BindGroupLayout, res: u32) -> Self {
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC;
        let a = texture_2d(
            device,
            "vector base scratch a",
            res,
            wgpu::TextureFormat::Rgba8Unorm,
            usage,
        );
        let b = texture_2d(
            device,
            "vector base scratch b",
            res,
            wgpu::TextureFormat::Rgba8Unorm,
            usage,
        );
        let a_view = a.create_view(&wgpu::TextureViewDescriptor::default());
        let b_view = b.create_view(&wgpu::TextureViewDescriptor::default());
        let samples = texture_2d(
            device,
            "vector base chart samples",
            res,
            wgpu::TextureFormat::R32Uint,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let samples_view = samples.create_view(&wgpu::TextureViewDescriptor::default());
        let bleed_bind = |view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("vector base bleed"),
                layout: bleed_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                }],
            })
        };
        Self {
            resolution: res,
            bleed_from_a: bleed_bind(&a_view),
            bleed_from_b: bleed_bind(&b_view),
            a,
            a_view,
            _b: b,
            b_view,
            samples,
            samples_view,
            uploaded_samples: None,
        }
    }
}

impl VectorBaseShader {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let texture_entry =
            |binding: u32, sample_type: wgpu::TextureSampleType| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            };
        let float_texture = wgpu::TextureSampleType::Float { filterable: false };
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("vector base layout"),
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
                texture_entry(1, float_texture),
                texture_entry(2, float_texture),
                texture_entry(3, wgpu::TextureSampleType::Uint),
                texture_entry(4, wgpu::TextureSampleType::Uint),
                texture_entry(5, wgpu::TextureSampleType::Uint),
                texture_entry(6, float_texture),
                texture_entry(7, float_texture),
                texture_entry(8, float_texture),
            ],
        });
        let bleed_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("vector base bleed layout"),
            entries: &[texture_entry(0, float_texture)],
        });
        let base_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vector base shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("vector_base.wgsl").into()),
        });
        let bleed_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vector bleed shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("vector_bleed.wgsl").into()),
        });
        let composite_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("vector base pipeline layout"),
                bind_group_layouts: &[Some(&composite_layout)],
                immediate_size: 0,
            });
        let bleed_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("vector base bleed pipeline layout"),
                bind_group_layouts: &[Some(&bleed_layout)],
                immediate_size: 0,
            });
        let pipeline = |label: &str,
                        layout: &wgpu::PipelineLayout,
                        module: &wgpu::ShaderModule,
                        entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs_fullscreen"),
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
                    module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let composite_pipeline = pipeline(
            "vector base composite pipeline",
            &composite_pipeline_layout,
            &base_shader,
            "fs_composite",
        );
        let bleed_pipeline = pipeline(
            "vector base bleed pipeline",
            &bleed_pipeline_layout,
            &bleed_shader,
            "fs_bleed",
        );
        let bleed_final_pipeline = pipeline(
            "vector base bleed final pipeline",
            &bleed_pipeline_layout,
            &bleed_shader,
            "fs_bleed_final",
        );
        Self {
            composite_layout,
            bleed_layout,
            composite_pipeline,
            bleed_pipeline,
            bleed_final_pipeline,
            scratch: None,
            last_used: false,
        }
    }

    /// Drop the scratch textures and chart sample mask, for example when the
    /// paint becomes inactive or its resolution changes.
    pub(crate) fn reset(&mut self) {
        self.scratch = None;
    }

    /// Evaluate Vector paint's Base channel into `target`. Returns false when
    /// the paint is not eligible, and the caller must use the CPU composite.
    pub(crate) fn try_render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        paint: &Paint,
        target: &wgpu::Texture,
        coverage_view: &wgpu::TextureView,
    ) -> bool {
        self.last_used = false;
        let Some(data) = build_base_data(paint) else {
            return false;
        };
        let res = paint.resolution();
        let Ok(samples) = paint.chart_samples() else {
            return false;
        };
        // The data texture helpers reject heights over the device limit.
        if res > device.limits().max_texture_dimension_2d {
            return false;
        }
        let max_dim = device.limits().max_texture_dimension_2d;
        if self
            .scratch
            .as_ref()
            .is_none_or(|scratch| scratch.resolution != res)
        {
            self.scratch = Some(Scratch::new(device, &self.bleed_layout, res));
        }
        let scratch = self.scratch.as_mut().expect("vector base scratch");
        if scratch
            .uploaded_samples
            .as_ref()
            .is_none_or(|old| !Arc::ptr_eq(old, &samples))
        {
            upload_samples(queue, &scratch.samples, res, &samples);
            scratch.uploaded_samples = Some(samples);
        }
        let Some(shapes) =
            data_texture_f32(device, queue, "vector base shapes", &data.shapes, max_dim)
        else {
            return false;
        };
        let Some(points) =
            data_texture_f32(device, queue, "vector base points", &data.points, max_dim)
        else {
            return false;
        };
        let Some(counts) = data_texture_u32(
            device,
            queue,
            "vector base tile counts",
            &data.tile_counts,
            max_dim,
        ) else {
            return false;
        };
        let Some(lists) = data_texture_u32(
            device,
            queue,
            "vector base tile lists",
            &data.tile_lists,
            max_dim,
        ) else {
            return false;
        };
        let Some(fills) =
            data_texture_f32(device, queue, "vector base fills", &data.fills, max_dim)
        else {
            return false;
        };
        let Some(stops) =
            data_texture_f32(device, queue, "vector base stops", &data.stops, max_dim)
        else {
            return false;
        };
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vector base globals"),
            size: std::mem::size_of::<VectorBaseGlobals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&uniform, 0, bytemuck::bytes_of(&data.globals));
        let shapes_view = shapes.create_view(&wgpu::TextureViewDescriptor::default());
        let points_view = points.create_view(&wgpu::TextureViewDescriptor::default());
        let counts_view = counts.create_view(&wgpu::TextureViewDescriptor::default());
        let lists_view = lists.create_view(&wgpu::TextureViewDescriptor::default());
        let fills_view = fills.create_view(&wgpu::TextureViewDescriptor::default());
        let stops_view = stops.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("vector base"),
            layout: &self.composite_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shapes_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&points_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&counts_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&lists_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&scratch.samples_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(coverage_view),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(&fills_view),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&stops_view),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("vector base"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("vector base composite"),
                color_attachments: &[fullscreen_attachment(&scratch.a_view)],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.composite_pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        for pass_index in 0..4 {
            let (dest_view, bleed_bind) = if pass_index % 2 == 0 {
                (&scratch.b_view, &scratch.bleed_from_a)
            } else {
                (&scratch.a_view, &scratch.bleed_from_b)
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("vector base bleed"),
                color_attachments: &[fullscreen_attachment(dest_view)],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(if pass_index == 3 {
                &self.bleed_final_pipeline
            } else {
                &self.bleed_pipeline
            });
            pass.set_bind_group(0, bleed_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &scratch.a,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: res,
                height: res,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        self.last_used = true;
        true
    }
}

#[cfg(test)]
mod tests {
    /// WebGL 2 compiles GLSL ES 3.00, which lacks bitCount, findLSB and the
    /// other bitfield builtins that naga emits for WGSL bit operations.
    #[test]
    fn shader_translates_to_glsl_es_300_without_bit_builtins() {
        let module = naga::front::wgsl::parse_str(include_str!("vector_base.wgsl"))
            .expect("parse vector_base.wgsl");
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("validate vector_base.wgsl");
        let options = naga::back::glsl::Options {
            version: naga::back::glsl::Version::Embedded {
                version: 300,
                is_webgl: true,
            },
            ..Default::default()
        };
        let pipeline_options = naga::back::glsl::PipelineOptions {
            shader_stage: naga::ShaderStage::Fragment,
            entry_point: "fs_composite".to_string(),
            multiview: None,
        };
        let mut glsl = String::new();
        let mut writer = naga::back::glsl::Writer::new(
            &mut glsl,
            &module,
            &info,
            &options,
            &pipeline_options,
            naga::proc::BoundsCheckPolicies::default(),
        )
        .expect("create GLSL ES 3.00 writer");
        writer.write().expect("write GLSL ES 3.00");
        assert!(
            glsl.starts_with("#version 300 es"),
            "unexpected GLSL header"
        );
        for builtin in [
            "bitCount(",
            "findLSB(",
            "findMSB(",
            "bitfieldExtract(",
            "bitfieldInsert(",
            "bitfieldReverse(",
        ] {
            assert!(
                !glsl.contains(builtin),
                "GLSL ES 3.00 output uses unsupported {builtin}"
            );
        }
    }
}
