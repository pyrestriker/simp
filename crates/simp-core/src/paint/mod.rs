//! Texture painting: auto unwrap, per-channel layer stacks, CPU brush/fill,
//! height-to-normal bake and PNG helpers.
//!
//! Each of the six channels (base colour, roughness, metalness, height,
//! occlusion, emissive) owns its own stack of three layers. Layers store RGBA8
//! pixels; an empty pixel buffer means a fully transparent layer, so untouched
//! layers cost no memory. Base colour and emissive are sRGB; the other four
//! channels are linear values in 0..=1 stored in all three colour bytes of the
//! layer.
//!
//! UVs come from `xatlas-rs-v2` and are stored per face corner, matching the
//! half-edge face order. Painting only touches texels covered by a UV triangle;
//! compositing bleeds covered texels outward by [`PADDING_PX`] pixels so a
//! stroke across a UV seam stays continuous under bilinear sampling.

mod atlas;
mod generator;
pub mod vector;

pub use vector::{
    Fill, GradientStop, PaintMode, Shape, ShapeInput, ShapeKind, Value, VectorLayer, VectorPaint,
    color_text,
};

use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::material::{MESH_BASE_COLOR, MESH_ROUGHNESS, linear_to_srgb};
#[cfg(not(target_arch = "wasm32"))]
use crate::mesh::VertId;
use crate::mesh::{FaceId, Mesh, triangulate};

/// Default texture side in pixels.
pub const DEFAULT_RESOLUTION: u32 = 1024;
/// Largest preview texture side in pixels.
pub const MAX_RESOLUTION: u32 = 2048;
/// Smallest texture side accepted by commands (small sizes are useful in tests).
pub const MIN_RESOLUTION: u32 = 64;
/// Offline Vector bake tile side in pixels.
pub const VECTOR_TILE_PX: u32 = 1024;
/// Largest offline Vector bake side in pixels.
pub const VECTOR_MAX_BAKE_RESOLUTION: u32 = 8192;
/// Layers in every channel stack.
pub const LAYER_COUNT: usize = 3;
/// Channels in the paint system.
pub const CHANNEL_COUNT: usize = 6;
/// Channel count of painted files saved before occlusion and emissive existed.
pub const LEGACY_CHANNEL_COUNT: usize = 4;
/// Texels bled outward from UV islands for seam padding.
pub const PADDING_PX: u32 = 4;
/// Strength of the height-to-normal slope.
pub const NORMAL_STRENGTH: f32 = 8.0;
/// Default names of the three layers.
pub const LAYER_NAMES: [&str; LAYER_COUNT] = ["Base", "Detail", "Accent"];

/// One paint channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Base,
    Roughness,
    Metalness,
    Height,
    Occlusion,
    Emissive,
}

impl Channel {
    pub const ALL: [Channel; CHANNEL_COUNT] = [
        Channel::Base,
        Channel::Roughness,
        Channel::Metalness,
        Channel::Height,
        Channel::Occlusion,
        Channel::Emissive,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Base => "base",
            Self::Roughness => "roughness",
            Self::Metalness => "metalness",
            Self::Height => "height",
            Self::Occlusion => "occlusion",
            Self::Emissive => "emissive",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "base" => Some(Self::Base),
            "roughness" | "rough" => Some(Self::Roughness),
            "metalness" | "metal" => Some(Self::Metalness),
            "height" => Some(Self::Height),
            "occlusion" | "ao" => Some(Self::Occlusion),
            "emissive" | "emission" => Some(Self::Emissive),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Base => 0,
            Self::Roughness => 1,
            Self::Metalness => 2,
            Self::Height => 3,
            Self::Occlusion => 4,
            Self::Emissive => 5,
        }
    }

    /// True when the channel stores an sRGB colour through `color` instead of
    /// a scalar through `value`.
    pub fn is_color(self) -> bool {
        matches!(self, Self::Base | Self::Emissive)
    }

    /// Default scalar value for a channel.
    pub fn default_value(self) -> f32 {
        match self {
            Self::Base => 0.5,
            Self::Roughness => MESH_ROUGHNESS,
            Self::Metalness => 0.0,
            Self::Height => 1.0,
            Self::Occlusion => 1.0,
            Self::Emissive => 0.0,
        }
    }

    /// Default background byte for a scalar channel.
    fn default_byte(self) -> u8 {
        match self {
            Self::Base => 0,
            Self::Roughness => (MESH_ROUGHNESS * 255.0).round() as u8,
            Self::Metalness => 0,
            Self::Height => 128,
            Self::Occlusion => 255,
            Self::Emissive => 0,
        }
    }
}

/// How a layer combines with the layers below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlendMode {
    Normal,
    Multiply,
    Add,
    Overlay,
    Erase,
}

impl BlendMode {
    pub const ALL: [BlendMode; 5] = [
        BlendMode::Normal,
        BlendMode::Multiply,
        BlendMode::Add,
        BlendMode::Overlay,
        BlendMode::Erase,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Multiply => "multiply",
            Self::Add => "add",
            Self::Overlay => "overlay",
            Self::Erase => "erase",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "normal" => Some(Self::Normal),
            "multiply" => Some(Self::Multiply),
            "add" => Some(Self::Add),
            "overlay" => Some(Self::Overlay),
            "erase" => Some(Self::Erase),
            _ => None,
        }
    }
}

/// One layer of one channel. Empty `pixels` means fully transparent.
#[derive(Clone, Debug)]
pub struct Layer {
    pub name: String,
    pub blend: BlendMode,
    pub opacity: f32,
    pub pixels: Arc<Vec<u8>>,
    painted: usize,
}

impl PartialEq for Layer {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && self.blend == other.blend
            && self.opacity == other.opacity
            && (Arc::ptr_eq(&self.pixels, &other.pixels) || self.pixels == other.pixels)
    }
}

impl Layer {
    fn transparent(name: &str) -> Self {
        Self {
            name: name.to_string(),
            blend: BlendMode::Normal,
            opacity: 1.0,
            pixels: Arc::new(Vec::new()),
            painted: 0,
        }
    }

    fn is_empty(&self) -> bool {
        self.pixels.is_empty()
    }

    fn pixel(&self, index: usize) -> [u8; 4] {
        if self.pixels.is_empty() {
            [0, 0, 0, 0]
        } else {
            let at = index * 4;
            [
                self.pixels[at],
                self.pixels[at + 1],
                self.pixels[at + 2],
                self.pixels[at + 3],
            ]
        }
    }

    /// Make the pixel buffer writable, allocating a transparent buffer first.
    fn writable(&mut self, resolution: u32) -> &mut Vec<u8> {
        let len = (resolution as usize) * (resolution as usize) * 4;
        let pixels = Arc::make_mut(&mut self.pixels);
        if pixels.is_empty() {
            pixels.resize(len, 0);
        }
        pixels
    }

    /// Clear the layer to transparent. Returns true when it had pixels.
    fn clear(&mut self) -> bool {
        let had = !self.is_empty();
        self.pixels = Arc::new(Vec::new());
        self.painted = 0;
        had
    }

    /// Finish a layer edit, releasing an allocation that stayed empty.
    fn finish_edit(&mut self, was_empty: bool, changed: usize, painted: usize) {
        if was_empty && changed == 0 {
            self.pixels = Arc::new(Vec::new());
            self.painted = 0;
        } else {
            self.painted = painted;
        }
    }
}

fn valid_layer_name(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= 64
}

fn valid_opacity(opacity: f32) -> bool {
    opacity.is_finite() && (0.0..=1.0).contains(&opacity)
}

/// Three layers for one channel.
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelStack {
    pub layers: [Layer; LAYER_COUNT],
}

impl ChannelStack {
    fn new() -> Self {
        Self {
            layers: std::array::from_fn(|index| Layer::transparent(LAYER_NAMES[index])),
        }
    }
}

/// UV coordinates per face corner, plus the vertex ids they belong to so a
/// topology change can be detected.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UvLayout {
    /// One UV per face corner, in face corner order.
    pub faces: Vec<Vec<[f32; 2]>>,
    /// Vertex id of each face corner, to detect topology changes.
    #[serde(default)]
    pub corner_verts: Vec<Vec<u32>>,
}

impl UvLayout {
    /// True when this layout matches the mesh faces and corner vertices.
    pub fn matches_mesh(&self, mesh: &Mesh) -> bool {
        if self.faces.len() != mesh.face_count() {
            return false;
        }
        for index in 0..mesh.face_count() {
            let face = FaceId::new(index as u32);
            let verts = mesh.face_verts(face);
            if self.faces[index].len() != verts.len() {
                return false;
            }
            if self.corner_verts.len() != self.faces.len() {
                return false;
            }
            let stored = &self.corner_verts[index];
            if stored.len() != verts.len()
                || stored.iter().zip(verts.iter()).any(|(a, b)| *a != b.raw())
            {
                return false;
            }
        }
        true
    }

    /// Fill in corner vertex ids from the mesh after loading a file.
    pub fn bind_mesh(&mut self, mesh: &Mesh) {
        self.corner_verts = (0..mesh.face_count())
            .map(|index| {
                mesh.face_verts(FaceId::new(index as u32))
                    .into_iter()
                    .map(|vert| vert.raw())
                    .collect()
            })
            .collect();
    }
}

/// One paint dab: a UV point and pressure in 0..=1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintDab {
    pub uv: [f32; 2],
    pub pressure: f32,
}

/// Settings for one brush stroke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintStrokeOptions {
    pub channel: Channel,
    pub layer: usize,
    pub color: [u8; 3],
    pub value: f32,
    pub radius: f32,
    pub hardness: f32,
    pub flow: f32,
    pub opacity: f32,
    pub erase: bool,
    pub invert: bool,
}

fn resolved_rgb(channel: Channel, color: [u8; 3], value: f32, invert: bool) -> [u8; 3] {
    if channel.is_color() {
        return color;
    }
    let value = if invert && channel == Channel::Height {
        1.0 - value
    } else {
        value
    };
    let byte = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    [byte, byte, byte]
}

fn validate_layer_value(layer: usize, value: f32) -> Result<(), String> {
    if layer >= LAYER_COUNT {
        return Err(format!("layer must be between 0 and {}", LAYER_COUNT - 1));
    }
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err("paint value must be between 0 and 1".into());
    }
    Ok(())
}

impl PaintStrokeOptions {
    /// The RGB bytes this stroke writes: the colour for `Base` and `Emissive`,
    /// or the scalar value for the other channels (`Height` flips the value
    /// with `invert`; other channels ignore it).
    pub fn resolved_color(&self) -> [u8; 3] {
        resolved_rgb(self.channel, self.color, self.value, self.invert)
    }

    pub fn validate(&self) -> Result<(), String> {
        validate_layer_value(self.layer, self.value)?;
        if !self.radius.is_finite() || !(0.001..=0.5).contains(&self.radius) {
            return Err("paint radius must be between 0.001 and 0.5 UV units".into());
        }
        for (name, value) in [
            ("hardness", self.hardness),
            ("flow", self.flow),
            ("opacity", self.opacity),
        ] {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(format!("paint {name} must be between 0 and 1"));
            }
        }
        Ok(())
    }
}

/// Settings for one fill operation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaintFillOptions {
    pub channel: Channel,
    pub layer: usize,
    pub color: [u8; 3],
    pub value: f32,
    pub erase: bool,
    pub invert: bool,
    pub uv: Option<[f32; 2]>,
}

impl PaintFillOptions {
    pub fn validate(&self) -> Result<(), String> {
        validate_layer_value(self.layer, self.value)?;
        if let Some(uv) = self.uv
            && (!uv[0].is_finite() || !uv[1].is_finite())
        {
            return Err("fill UV must be finite".into());
        }
        Ok(())
    }
}

/// Metadata for one layer on disk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerMeta {
    pub name: String,
    pub blend: BlendMode,
    pub opacity: f32,
    /// Texture entry name in the `.simp` container, or `None` when transparent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,
}

/// Metadata for one channel on disk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChannelMeta {
    pub layers: Vec<LayerMeta>,
}

/// Paint metadata stored in `doc.json`; pixels live in PNG entries.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PaintMeta {
    pub resolution: u32,
    pub uv: UvLayout,
    pub channels: Vec<ChannelMeta>,
}

/// Cached UV coverage and 4x4 chart sample masks per resolution. Clones of
/// one paint share the cache, so channels, previews and incremental Vector
/// edits reuse one rasterization of the UV layout. Entries only match while
/// they share the paint's current UV layout allocation.
#[derive(Debug, Default)]
struct CoverageCache {
    entries: std::sync::Mutex<HashMap<u32, CachedCoverage>>,
}

#[derive(Debug)]
struct CachedCoverage {
    uv: Arc<SharedUv>,
    coverage: Arc<Vec<u8>>,
    samples: Option<Arc<Vec<u16>>>,
}

/// Coverage mask and 4x4 chart sample masks returned by
/// `coverage_with_samples`.
type CoverageAndSamples = (Arc<Vec<u8>>, Arc<Vec<u16>>);

/// Shared UV layout with a unique version number for cheap change checks.
/// Clones of one paint share this allocation.
#[derive(Clone, Debug)]
struct SharedUv {
    version: u64,
    layout: UvLayout,
}

impl std::ops::Deref for SharedUv {
    type Target = UvLayout;

    fn deref(&self) -> &UvLayout {
        &self.layout
    }
}

/// Shared coverage mask bytes with a unique version number. The mask and its
/// version always change together.
#[derive(Debug)]
struct CoverageMask {
    version: u64,
    bytes: Vec<u8>,
}

impl std::ops::Deref for CoverageMask {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.bytes
    }
}

/// Next unique version for shared UV layouts and coverage masks. `0` is
/// reserved for the empty default paint state.
static NEXT_VERSION: AtomicU64 = AtomicU64::new(1);

fn next_version() -> u64 {
    NEXT_VERSION.fetch_add(1, Ordering::Relaxed)
}

fn shared_uv(layout: UvLayout) -> Arc<SharedUv> {
    Arc::new(SharedUv {
        version: next_version(),
        layout,
    })
}

fn coverage_mask(bytes: Vec<u8>) -> Arc<CoverageMask> {
    Arc::new(CoverageMask {
        version: next_version(),
        bytes,
    })
}

/// Result of comparing two paint states for an incremental Vector update.
#[derive(Clone, Debug, PartialEq)]
pub enum VectorChange {
    /// The two states have equal paint data.
    Unchanged,
    /// Only Vector shapes differ, in one channel, and every changed shape is
    /// inside these UV bounds `[min_u, min_v, max_u, max_v]`.
    Region(Channel, [f32; 4]),
    /// Any other difference, or the states are not comparable Vector paint.
    Complex,
}

/// A complete paint state: mode, UVs, coverage mask, six channel stacks and
/// the Vector shape source.
#[derive(Clone, Debug)]
pub struct Paint {
    mode: PaintMode,
    resolution: u32,
    /// Shared UV layout. Clones and sync snapshots share this allocation.
    uv: Arc<SharedUv>,
    channels: [ChannelStack; CHANNEL_COUNT],
    vector: VectorPaint,
    /// Shared coverage mask; its version changes with every new mask.
    coverage: Arc<CoverageMask>,
    coverage_cache: Arc<CoverageCache>,
}

impl Default for Paint {
    fn default() -> Self {
        Self {
            mode: PaintMode::Unset,
            resolution: 0,
            uv: Arc::new(SharedUv {
                version: 0,
                layout: UvLayout::default(),
            }),
            channels: std::array::from_fn(|_| ChannelStack::new()),
            vector: VectorPaint::new(),
            coverage: Arc::new(CoverageMask {
                version: 0,
                bytes: Vec::new(),
            }),
            coverage_cache: Arc::new(CoverageCache::default()),
        }
    }
}

impl PartialEq for Paint {
    fn eq(&self, other: &Self) -> bool {
        self.mode == other.mode
            && self.resolution == other.resolution
            && (Arc::ptr_eq(&self.uv, &other.uv) || self.uv.layout == other.uv.layout)
            && self.channels == other.channels
            && self.vector == other.vector
            && (Arc::ptr_eq(&self.coverage, &other.coverage)
                || self.coverage.version == other.coverage.version
                || self.coverage.bytes == other.coverage.bytes)
    }
}

/// Default base colour in sRGB bytes.
pub fn default_base_color() -> [u8; 3] {
    [
        (linear_to_srgb(MESH_BASE_COLOR[0]) * 255.0).round() as u8,
        (linear_to_srgb(MESH_BASE_COLOR[1]) * 255.0).round() as u8,
        (linear_to_srgb(MESH_BASE_COLOR[2]) * 255.0).round() as u8,
    ]
}

/// Default background colour of one channel, in bytes.
pub fn channel_default_rgb(channel: Channel) -> [u8; 3] {
    match channel {
        Channel::Base => default_base_color(),
        Channel::Emissive => [0, 0, 0],
        other => {
            let value = other.default_byte();
            [value, value, value]
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn unwrap_xatlas(mesh: &Mesh, resolution: u32) -> Result<Vec<Vec<[f32; 2]>>, String> {
    let mut tri_ids: Vec<[VertId; 3]> = Vec::new();
    let mut lookup: HashMap<[u32; 3], usize> = HashMap::new();
    for face_index in 0..mesh.face_count() {
        let face = FaceId::new(face_index as u32);
        let verts = mesh.face_verts(face);
        let points: Vec<Vec3> = verts.iter().map(|vert| mesh.position(*vert)).collect();
        let corners: Vec<u32> = (0..points.len() as u32).collect();
        let mut local = Vec::new();
        triangulate::triangulate_into(&points, &corners, &mut local)
            .map_err(|error| format!("face {face_index} cannot be triangulated: {error}"))?;
        for tri in local {
            let ids = [
                verts[tri[0] as usize],
                verts[tri[1] as usize],
                verts[tri[2] as usize],
            ];
            let mut key = [ids[0].raw(), ids[1].raw(), ids[2].raw()];
            key.sort_unstable();
            lookup.entry(key).or_insert(face_index);
            tri_ids.push(ids);
        }
    }
    if tri_ids.is_empty() {
        return Err("the mesh has no triangles to unwrap".into());
    }
    let positions: Vec<f32> = mesh
        .positions()
        .flat_map(|point| point.to_array())
        .collect();
    let indices: Vec<u32> = tri_ids
        .iter()
        .flat_map(|tri| tri.iter().map(|vert| vert.raw()))
        .collect();

    use xatlas_rs_v2 as xatlas;
    let decl = xatlas::MeshDecl {
        vertex_position_data: xatlas::MeshData::Contiguous(&positions),
        index_data: Some(xatlas::IndexData::U32(&indices)),
        face_count: tri_ids.len() as u32,
        epsilon: 1.0e-4,
        ..Default::default()
    };
    let mut atlas = xatlas::Xatlas::new();
    atlas
        .add_mesh(&decl)
        .map_err(|error| format!("auto unwrap failed: {error:?}"))?;
    let pack = xatlas::PackOptions {
        resolution,
        padding: 2,
        bilinear: true,
        ..Default::default()
    };
    atlas.generate(&xatlas::ChartOptions::default(), &pack);
    let width = atlas.width().max(1) as f32;
    let height = atlas.height().max(1) as f32;
    let meshes = atlas.meshes();
    let unwrapped = meshes
        .first()
        .ok_or_else(|| "auto unwrap produced no mesh".to_string())?;

    let mut faces: Vec<Vec<Option<[f32; 2]>>> = (0..mesh.face_count())
        .map(|index| vec![None; mesh.face_degree(FaceId::new(index as u32))])
        .collect();
    for tri in unwrapped.index_array.as_chunks::<3>().0 {
        let mut key = [0u32; 3];
        let mut uvs = [[0.0f32; 2]; 3];
        for (slot, index) in tri.iter().enumerate() {
            let vertex = unwrapped
                .vertex_array
                .get(*index as usize)
                .ok_or_else(|| "auto unwrap returned a bad vertex index".to_string())?;
            key[slot] = vertex.xref;
            uvs[slot] = [vertex.uv[0] / width, vertex.uv[1] / height];
        }
        key.sort_unstable();
        let Some(face) = lookup.get(&key).copied() else {
            continue;
        };
        let face_verts = mesh.face_verts(FaceId::new(face as u32));
        for (slot, index) in tri.iter().enumerate() {
            let vertex = &unwrapped.vertex_array[*index as usize];
            if let Some(corner) = face_verts.iter().position(|vert| vert.raw() == vertex.xref) {
                if let Some(existing) = faces[face][corner]
                    && existing != uvs[slot]
                {
                    return Err(format!(
                        "auto unwrap split face {face} across UV charts; triangulate the mesh first"
                    ));
                }
                faces[face][corner] = Some(uvs[slot]);
            }
        }
    }
    let mut out = Vec::with_capacity(faces.len());
    for (face_index, face) in faces.into_iter().enumerate() {
        let mut uvs = Vec::with_capacity(face.len());
        for (corner, uv) in face.into_iter().enumerate() {
            let uv = uv.ok_or_else(|| {
                format!("auto unwrap did not cover face {face_index} corner {corner}")
            })?;
            if !uv[0].is_finite() || !uv[1].is_finite() {
                return Err("auto unwrap produced a non-finite UV".into());
            }
            uvs.push(uv);
        }
        out.push(uvs);
    }
    Ok(out)
}

/// Six-chart box projection used by the WebAssembly build. Each face is put
/// in one of six axis-facing charts laid out in a 3 x 2 grid, so every face
/// gets finite UVs inside the atlas without threads or C++ code.
#[cfg(any(target_arch = "wasm32", test))]
fn unwrap_box(mesh: &Mesh, resolution: u32) -> Result<Vec<Vec<[f32; 2]>>, String> {
    const CHARTS: usize = 6;
    let mut bounds = [(
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ); CHARTS];
    let mut projected: Vec<(usize, Vec<[f32; 2]>)> = Vec::with_capacity(mesh.face_count());
    for face_index in 0..mesh.face_count() {
        let points = mesh.face_positions(FaceId::new(face_index as u32));
        if points.len() < 3 {
            return Err(format!("face {face_index} has fewer than three corners"));
        }
        let mut normal = Vec3::ZERO;
        for index in 0..points.len() {
            let a = points[index];
            let b = points[(index + 1) % points.len()];
            normal.x += (a.y - b.y) * (a.z + b.z);
            normal.y += (a.z - b.z) * (a.x + b.x);
            normal.z += (a.x - b.x) * (a.y + b.y);
        }
        let abs = normal.abs();
        let chart = if abs.x >= abs.y && abs.x >= abs.z {
            usize::from(normal.x < 0.0)
        } else if abs.y >= abs.x && abs.y >= abs.z {
            2 + usize::from(normal.y < 0.0)
        } else {
            4 + usize::from(normal.z < 0.0)
        };
        let uvs: Vec<[f32; 2]> = points
            .iter()
            .map(|point| match chart {
                0 => [-point.z, point.y],
                1 => [point.z, point.y],
                2 => [point.x, point.z],
                3 => [point.x, -point.z],
                4 => [point.x, point.y],
                _ => [-point.x, point.y],
            })
            .collect();
        let bound = &mut bounds[chart];
        for uv in &uvs {
            bound.0 = bound.0.min(uv[0]);
            bound.1 = bound.1.min(uv[1]);
            bound.2 = bound.2.max(uv[0]);
            bound.3 = bound.3.max(uv[1]);
        }
        projected.push((chart, uvs));
    }

    let margin = (1.0 / resolution as f32).max(0.0005) as f64;
    let cell_width = 1.0 / 3.0;
    let cell_height = 0.5;
    let inner_width = (cell_width - 2.0 * margin).max(0.0);
    let inner_height = (cell_height - 2.0 * margin).max(0.0);
    let mut faces = Vec::with_capacity(projected.len());
    for (chart, uvs) in projected {
        let (min_u, min_v, max_u, max_v) = bounds[chart];
        let span_u = ((max_u - min_u) as f64).max(1e-6);
        let span_v = ((max_v - min_v) as f64).max(1e-6);
        let scale = (inner_width / span_u).min(inner_height / span_v);
        let used_u = span_u * scale;
        let used_v = span_v * scale;
        let col = (chart % 3) as f64;
        let row = (chart / 3) as f64;
        let origin_u = col * cell_width + margin + (inner_width - used_u) * 0.5;
        let origin_v = row * cell_height + margin + (inner_height - used_v) * 0.5;
        faces.push(
            uvs.into_iter()
                .map(|uv| {
                    let u = origin_u + (uv[0] as f64 - min_u as f64) * scale;
                    let v = origin_v + (uv[1] as f64 - min_v as f64) * scale;
                    [u.clamp(0.0, 1.0) as f32, v.clamp(0.0, 1.0) as f32]
                })
                .collect(),
        );
    }
    Ok(faces)
}

impl Paint {
    /// True when a UV layout and layers exist.
    pub fn is_active(&self) -> bool {
        self.resolution > 0 && !self.uv.faces.is_empty()
    }

    pub fn resolution(&self) -> u32 {
        self.resolution
    }

    /// Vector source, even while paint is inactive.
    pub fn vector_source(&self) -> &VectorPaint {
        &self.vector
    }

    /// Number of vector shapes in a Vector document, 0 otherwise.
    pub fn vector_shape_count(&self) -> usize {
        if self.mode == PaintMode::Vector {
            self.vector.shape_count()
        } else {
            0
        }
    }

    /// Current paint mode.
    pub fn mode(&self) -> PaintMode {
        self.mode
    }

    /// True when this is Vector mode.
    pub fn is_vector(&self) -> bool {
        self.mode == PaintMode::Vector
    }

    /// True when paint is unwrapped in Vector mode.
    pub fn is_unwrapped_vector(&self) -> bool {
        self.mode == PaintMode::Vector && self.is_active()
    }

    /// Mode-only paint state, for a chosen mode before unwrapping.
    pub fn mode_only(mode: PaintMode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }

    /// Vector shape source for an unwrapped Vector document.
    pub fn vector(&self) -> Result<&VectorPaint, String> {
        if self.is_unwrapped_vector() {
            Ok(&self.vector)
        } else {
            Err(
                "paint.shape commands need Vector paint; unwrap the mesh in Vector mode first"
                    .into(),
            )
        }
    }

    /// Mutable Vector shape source for an unwrapped Vector document.
    pub fn vector_mut(&mut self) -> Result<&mut VectorPaint, String> {
        if self.is_unwrapped_vector() {
            Ok(&mut self.vector)
        } else {
            Err(
                "paint.shape commands need Vector paint; unwrap the mesh in Vector mode first"
                    .into(),
            )
        }
    }

    /// True when any pixel texel or vector shape exists.
    pub fn has_content(&self) -> bool {
        self.channels
            .iter()
            .any(|stack| stack.layers.iter().any(|layer| !layer.is_empty()))
            || !self.vector.is_empty()
    }

    /// Change paint mode when the current paint has no content. Empty
    /// unwrapped paint keeps its UV layout and gets fresh layer stacks.
    pub fn set_mode(&mut self, mode: PaintMode) -> Result<(), String> {
        if mode == PaintMode::Unset {
            return Err("paint mode must be pixel or vector".into());
        }
        if self.mode == mode {
            return Ok(());
        }
        if self.has_content() {
            return Err("clear all paint before changing paint mode".into());
        }
        self.mode = mode;
        self.channels = std::array::from_fn(|_| ChannelStack::new());
        self.vector = VectorPaint::new();
        Ok(())
    }

    /// Record the mesh corner vertex ids on the loaded UV layout.
    pub fn bind_mesh(&mut self, mesh: &Mesh) {
        let shared = Arc::make_mut(&mut self.uv);
        shared.version = next_version();
        shared.layout.bind_mesh(mesh);
    }

    /// Give faces added after `old_face_count` their own UV atlas cells
    /// without touching the existing faces, layer pixels or covered texels.
    /// Each new face is packed into a free square cell of the current atlas,
    /// with as much empty margin around the old charts as the free space
    /// allows. Small textures fall back to tighter margins and smaller cells
    /// (down to 1x1 px); returns an error when no free cell fits each new face.
    pub fn append_faces(&mut self, mesh: &Mesh, old_face_count: usize) -> Result<(), String> {
        if !self.is_active() {
            return Ok(());
        }
        if old_face_count != self.uv.faces.len() || old_face_count > mesh.face_count() {
            return Err("paint UVs do not match the existing mesh faces".into());
        }
        let new_faces = mesh.face_count() - old_face_count;
        if new_faces == 0 {
            return Ok(());
        }
        let res = self.resolution as usize;
        if self.coverage.len() != res * res {
            return Err("paint coverage mask does not match the texture size".into());
        }
        let (cell, placements) = atlas::allocate_new_face_cells(&self.coverage, res, new_faces)?;
        let mut added = UvLayout::default();
        added.faces.reserve(new_faces);
        added.corner_verts.reserve(new_faces);
        for (offset, &(cell_x, cell_y)) in placements.iter().enumerate() {
            let index = old_face_count + offset;
            let verts = mesh.face_verts(FaceId::new(index as u32));
            if verts.len() < 3 {
                return Err(format!("new face {index} needs at least three corners"));
            }
            let points: Vec<Vec3> = verts.iter().map(|vert| mesh.position(*vert)).collect();
            let uvs = atlas::face_chart_uvs(&points, cell_x, cell_y, cell, res);
            added.faces.push(uvs);
            added
                .corner_verts
                .push(verts.iter().map(|vert| vert.raw()).collect());
        }
        let added_coverage = rasterize_coverage_from_uv(&added, self.resolution)?;
        let mut coverage = self.coverage.to_vec();
        for (slot, value) in coverage.iter_mut().zip(added_coverage) {
            if value != 0 {
                *slot = 1;
            }
        }
        let mut layout = self.uv.layout.clone();
        layout.faces.reserve(new_faces);
        layout.corner_verts.reserve(new_faces);
        layout.faces.extend(added.faces);
        layout.corner_verts.extend(added.corner_verts);
        let mut updated = self.clone();
        updated.uv = shared_uv(layout);
        updated.coverage = coverage_mask(coverage);
        updated.validate(mesh)?;
        *self = updated;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn uv_mut_for_test(&mut self) -> &mut UvLayout {
        let shared = Arc::make_mut(&mut self.uv);
        shared.version = next_version();
        &mut shared.layout
    }

    pub fn uv(&self) -> &UvLayout {
        &self.uv.layout
    }

    /// Version of the shared UV layout; changes whenever a new layout is built.
    pub fn uv_version(&self) -> u64 {
        self.uv.version
    }

    pub fn coverage(&self) -> &[u8] {
        &self.coverage.bytes
    }

    /// Version of the coverage mask; changes whenever a new mask is built.
    pub fn coverage_version(&self) -> u64 {
        self.coverage.version
    }

    /// True when both paints share the same UV layout allocation.
    pub fn shares_uv(&self, other: &Paint) -> bool {
        Arc::ptr_eq(&self.uv, &other.uv)
    }

    /// True when both paints share the same UV layout allocation and coverage
    /// mask version. Sync paths use this cheap check and take the full upload
    /// path when it is false.
    pub fn shares_layout(&self, other: &Paint) -> bool {
        Arc::ptr_eq(&self.uv, &other.uv) && self.coverage.version == other.coverage.version
    }

    /// Cheap change check for sync snapshots: same mode, resolution, shared UV
    /// layout, coverage mask version, layer metadata and shared pixel buffers,
    /// and Vector source. Equal content in new allocations or pixel buffers
    /// counts as changed so callers take the safe full upload path.
    pub fn snapshot_matches(&self, other: &Paint) -> bool {
        self.mode == other.mode
            && self.resolution == other.resolution
            && self.shares_layout(other)
            && self
                .channels
                .iter()
                .zip(other.channels.iter())
                .all(|(a, b)| {
                    a.layers.iter().zip(b.layers.iter()).all(|(a, b)| {
                        a.name == b.name
                            && a.blend == b.blend
                            && a.opacity == b.opacity
                            && Arc::ptr_eq(&a.pixels, &b.pixels)
                    })
                })
            && self.vector == other.vector
    }

    /// Cached 4x4 chart sample mask for every texel at the paint resolution.
    /// Bit `sy * 4 + sx` marks a subsample inside a UV chart. Needs an
    /// unwrapped layout.
    pub fn chart_samples(&self) -> Result<Arc<Vec<u16>>, String> {
        if !self.is_active() {
            return Err("there are no paint layers; run paint.unwrap first".into());
        }
        Ok(self.coverage_with_samples(self.resolution)?.1)
    }

    pub fn layer(&self, channel: Channel, layer: usize) -> Option<&Layer> {
        self.channels
            .get(channel.index())
            .and_then(|stack| stack.layers.get(layer))
    }

    /// Number of painted texels in a Pixel layer (alpha > 0), or shapes in a
    /// Vector layer.
    pub fn painted_texels(&self, channel: Channel, layer: usize) -> usize {
        if self.mode == PaintMode::Vector {
            self.vector
                .layer(channel, layer)
                .map_or(0, |record| record.shapes.len())
        } else {
            self.layer(channel, layer).map_or(0, |layer| layer.painted)
        }
    }

    /// True when any layer of `channel` has painted texels or shapes.
    pub fn channel_painted(&self, channel: Channel) -> bool {
        if self.mode == PaintMode::Vector {
            self.vector.channel_shape_count(channel) > 0
        } else {
            (0..LAYER_COUNT).any(|layer| self.painted_texels(channel, layer) > 0)
        }
    }

    /// Auto unwrap a mesh and create fresh default layers.
    ///
    /// Desktop builds use the xatlas chart packer. The WebAssembly build uses a
    /// deterministic six-chart box projection because xatlas needs threads and a
    /// C++ toolchain that the browser target does not have.
    pub fn unwrap(mesh: &Mesh, resolution: u32) -> Result<Self, String> {
        Self::unwrap_mode(mesh, resolution, PaintMode::Pixel)
    }

    /// Auto unwrap a mesh and create fresh default layers for `mode`.
    pub fn unwrap_mode(mesh: &Mesh, resolution: u32, mode: PaintMode) -> Result<Self, String> {
        let mode = match mode {
            PaintMode::Unset => PaintMode::Pixel,
            other => other,
        };
        if mesh.face_count() == 0 {
            return Err("there is no mesh to unwrap".into());
        }
        if !(MIN_RESOLUTION..=MAX_RESOLUTION).contains(&resolution) {
            return Err(format!(
                "paint resolution must be between {MIN_RESOLUTION} and {MAX_RESOLUTION}"
            ));
        }
        #[cfg(not(target_arch = "wasm32"))]
        let faces = unwrap_xatlas(mesh, resolution)?;
        #[cfg(target_arch = "wasm32")]
        let faces = unwrap_box(mesh, resolution)?;
        let mut layout = UvLayout {
            faces,
            corner_verts: Vec::with_capacity(mesh.face_count()),
        };
        layout.bind_mesh(mesh);
        let coverage = rasterize_coverage_from_uv(&layout, resolution)?;
        Ok(Self {
            mode,
            resolution,
            uv: shared_uv(layout),
            channels: std::array::from_fn(|_| ChannelStack::new()),
            vector: VectorPaint::new(),
            coverage: coverage_mask(coverage),
            coverage_cache: Arc::new(CoverageCache::default()),
        })
    }

    /// Check the paint state against its mesh and its own limits.
    pub fn validate(&self, mesh: &Mesh) -> Result<(), String> {
        if self.mode == PaintMode::Vector {
            self.vector.validate()?;
        }
        if !self.is_active() {
            return Ok(());
        }
        if !(MIN_RESOLUTION..=MAX_RESOLUTION).contains(&self.resolution) {
            return Err(format!(
                "paint resolution {} is outside {MIN_RESOLUTION}..={MAX_RESOLUTION}",
                self.resolution
            ));
        }
        if !self.uv.matches_mesh(mesh) {
            return Err("paint UVs do not match the mesh faces".into());
        }
        for (face_index, face) in self.uv.faces.iter().enumerate() {
            for (corner, uv) in face.iter().enumerate() {
                if !uv[0].is_finite() || !uv[1].is_finite() {
                    return Err(format!(
                        "paint UV at face {face_index} corner {corner} is not finite"
                    ));
                }
                if !(-0.001..=1.001).contains(&uv[0]) || !(-0.001..=1.001).contains(&uv[1]) {
                    return Err(format!(
                        "paint UV at face {face_index} corner {corner} is outside 0..=1"
                    ));
                }
            }
        }
        let expected = (self.resolution as usize) * (self.resolution as usize) * 4;
        for (channel_index, stack) in self.channels.iter().enumerate() {
            for (layer_index, layer) in stack.layers.iter().enumerate() {
                if !valid_layer_name(&layer.name) {
                    return Err(format!(
                        "paint layer {layer_index} of channel {channel_index} has a name that is not 1 to 64 characters"
                    ));
                }
                if !valid_opacity(layer.opacity) {
                    return Err(format!(
                        "paint layer {layer_index} of channel {channel_index} has opacity outside 0..=1"
                    ));
                }
                if self.mode != PaintMode::Vector
                    && !layer.pixels.is_empty()
                    && layer.pixels.len() != expected
                {
                    return Err(format!(
                        "paint layer {layer_index} of channel {channel_index} has {} bytes, expected {expected}",
                        layer.pixels.len()
                    ));
                }
            }
        }
        let texels = (self.resolution as usize) * (self.resolution as usize);
        if self.coverage.len() != texels {
            return Err("paint coverage mask does not match the texture size".into());
        }
        Ok(())
    }

    /// UV coordinate at a point on a face, interpolated over the face triangles.
    pub fn uv_at_point(&self, mesh: &Mesh, face: FaceId, point: Vec3) -> Option<[f32; 2]> {
        let index = face.index();
        let uvs = self.uv.faces.get(index)?;
        let points = mesh.face_positions(face);
        if points.len() < 3 || uvs.len() != points.len() {
            return None;
        }
        let corners: Vec<u32> = (0..points.len() as u32).collect();
        let mut tris = Vec::new();
        triangulate::triangulate_into(&points, &corners, &mut tris).ok()?;
        for tri in tris {
            let a = points[tri[0] as usize];
            let b = points[tri[1] as usize];
            let c = points[tri[2] as usize];
            let v0 = b - a;
            let v1 = c - a;
            let v2 = point - a;
            let d00 = v0.dot(v0);
            let d01 = v0.dot(v1);
            let d11 = v1.dot(v1);
            let d20 = v2.dot(v0);
            let d21 = v2.dot(v1);
            let denom = d00 * d11 - d01 * d01;
            if denom.abs() < 1e-12 {
                continue;
            }
            let v = (d11 * d20 - d01 * d21) / denom;
            let w = (d00 * d21 - d01 * d20) / denom;
            let u = 1.0 - v - w;
            if u >= -1e-4 && v >= -1e-4 && w >= -1e-4 {
                let uv0 = Vec2::from_array(uvs[tri[0] as usize]);
                let uv1 = Vec2::from_array(uvs[tri[1] as usize]);
                let uv2 = Vec2::from_array(uvs[tri[2] as usize]);
                let uv = uv0 * u + uv1 * v + uv2 * w;
                return Some([uv.x, uv.y]);
            }
        }
        None
    }

    /// Surface point on a face at a UV coordinate, the inverse of
    /// [`Self::uv_at_point`]. Returns the first face whose UV triangle contains
    /// `uv` and the interpolated 3D point on that face.
    pub fn point_at_uv(&self, mesh: &Mesh, uv: [f32; 2]) -> Option<(FaceId, Vec3)> {
        if !uv[0].is_finite()
            || !uv[1].is_finite()
            || !(0.0..=1.0).contains(&uv[0])
            || !(0.0..=1.0).contains(&uv[1])
        {
            return None;
        }
        for (index, uvs) in self.uv.faces.iter().enumerate() {
            // Most faces miss the point; test their UV bounds before walking
            // or triangulating the mesh face.
            let (mut min_u, mut max_u, mut min_v, mut max_v) =
                (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
            for corner in uvs {
                min_u = min_u.min(corner[0]);
                max_u = max_u.max(corner[0]);
                min_v = min_v.min(corner[1]);
                max_v = max_v.max(corner[1]);
            }
            if uv[0] < min_u || uv[0] > max_u || uv[1] < min_v || uv[1] > max_v {
                continue;
            }
            let face = FaceId::new(index as u32);
            let points = mesh.face_positions(face);
            if points.len() < 3 || uvs.len() != points.len() {
                continue;
            }
            let corners: Vec<u32> = (0..points.len() as u32).collect();
            let mut tris = Vec::new();
            if triangulate::triangulate_into(&points, &corners, &mut tris).is_err() {
                continue;
            }
            for tri in tris {
                let uv0 = Vec2::from_array(uvs[tri[0] as usize]);
                let uv1 = Vec2::from_array(uvs[tri[1] as usize]);
                let uv2 = Vec2::from_array(uvs[tri[2] as usize]);
                let edge_a = uv1 - uv0;
                let edge_b = uv2 - uv0;
                let denom = edge_a.x * edge_b.y - edge_a.y * edge_b.x;
                if denom.abs() < 1e-12 {
                    continue;
                }
                let rel = Vec2::from_array(uv) - uv0;
                let v = (rel.x * edge_b.y - rel.y * edge_b.x) / denom;
                let w = (edge_a.x * rel.y - edge_a.y * rel.x) / denom;
                let u = 1.0 - v - w;
                if u >= -1e-4 && v >= -1e-4 && w >= -1e-4 {
                    let a = points[tri[0] as usize];
                    let b = points[tri[1] as usize];
                    let c = points[tri[2] as usize];
                    return Some((face, a * u + b * v + c * w));
                }
            }
        }
        None
    }

    /// Triangulate the UV faces into UV-space triangles, for drawing the map.
    pub fn uv_triangles(&self) -> Vec<[[f32; 2]; 3]> {
        let mut out = Vec::new();
        for face in &self.uv.faces {
            if face.len() < 3 {
                continue;
            }
            let corners: Vec<u32> = (0..face.len() as u32).collect();
            let points: Vec<Vec3> = face.iter().map(|uv| Vec3::new(uv[0], uv[1], 0.0)).collect();
            let mut tris = Vec::new();
            if triangulate::triangulate_into(&points, &corners, &mut tris).is_err() {
                continue;
            }
            for tri in tris {
                out.push([
                    face[tri[0] as usize],
                    face[tri[1] as usize],
                    face[tri[2] as usize],
                ]);
            }
        }
        out
    }

    /// Paint a list of dabs into one layer. Returns the number of changed texels.
    pub fn stroke(
        &mut self,
        options: &PaintStrokeOptions,
        dabs: &[PaintDab],
    ) -> Result<usize, String> {
        if self.mode == PaintMode::Vector {
            return Err("paint.stroke: this command is for Pixel paint only".into());
        }
        options.validate()?;
        if !self.is_active() {
            return Err("there are no paint layers; run paint.unwrap first".into());
        }
        if dabs.is_empty() {
            return Err("paint stroke needs at least one dab".into());
        }
        for dab in dabs {
            if !dab.uv[0].is_finite() || !dab.uv[1].is_finite() {
                return Err("paint dab UV is not finite".into());
            }
            if !dab.pressure.is_finite() || !(0.0..=1.0).contains(&dab.pressure) {
                return Err("paint dab pressure must be between 0 and 1".into());
            }
        }
        let resolution = self.resolution;
        let res = resolution as usize;
        let layer = &mut self.channels[options.channel.index()].layers[options.layer];
        if options.erase && layer.is_empty() {
            return Ok(0);
        }
        let was_empty = layer.is_empty();
        let mut painted = layer.painted;
        let pixels = layer.writable(resolution);
        let coverage = &self.coverage;
        let target = options.resolved_color();
        let radius_px = options.radius * resolution as f32;
        let mut changed = 0usize;
        for dab in dabs {
            let cx = dab.uv[0] * resolution as f32;
            let cy = dab.uv[1] * resolution as f32;
            let min_x = (cx - radius_px).floor().max(0.0) as i32;
            let max_x = (cx + radius_px).ceil().min(resolution as f32 - 1.0) as i32;
            let min_y = (cy - radius_px).floor().max(0.0) as i32;
            let max_y = (cy + radius_px).ceil().min(resolution as f32 - 1.0) as i32;
            if min_x > max_x || min_y > max_y {
                continue;
            }
            for y in min_y..=max_y {
                for x in min_x..=max_x {
                    let index = y as usize * res + x as usize;
                    if coverage[index] == 0 {
                        continue;
                    }
                    let dx = (x as f32 + 0.5) - cx;
                    let dy = (y as f32 + 0.5) - cy;
                    let distance = (dx * dx + dy * dy).sqrt();
                    if distance > radius_px {
                        continue;
                    }
                    let t = if radius_px > 0.0 {
                        distance / radius_px
                    } else {
                        1.0
                    };
                    let falloff = if t <= options.hardness {
                        1.0
                    } else if options.hardness >= 1.0 {
                        0.0
                    } else {
                        let x = ((t - options.hardness) / (1.0 - options.hardness)).clamp(0.0, 1.0);
                        1.0 - x * x * (3.0 - 2.0 * x)
                    };
                    let alpha = dab.pressure * options.flow * options.opacity * falloff;
                    if alpha <= 0.0 {
                        continue;
                    }
                    let at = index * 4;
                    let old_alpha = pixels[at + 3];
                    if options.erase {
                        let old_alpha = old_alpha as f32 / 255.0;
                        let new_alpha = old_alpha * (1.0 - alpha);
                        let new_byte = (new_alpha * 255.0).round() as u8;
                        if new_byte != pixels[at + 3] {
                            pixels[at + 3] = new_byte;
                            if new_byte == 0 {
                                pixels[at] = 0;
                                pixels[at + 1] = 0;
                                pixels[at + 2] = 0;
                            }
                            if old_alpha > 0.0 && new_byte == 0 {
                                painted -= 1;
                            }
                            changed += 1;
                        }
                    } else if over_pixel(&mut pixels[at..at + 4], target, alpha) {
                        if old_alpha == 0 && pixels[at + 3] > 0 {
                            painted += 1;
                        }
                        changed += 1;
                    }
                }
            }
        }
        layer.finish_edit(was_empty, changed, painted);
        Ok(changed)
    }

    /// Fill a whole layer, or one UV island when `options.uv` is given.
    pub fn fill(&mut self, options: &PaintFillOptions) -> Result<usize, String> {
        if self.mode == PaintMode::Vector {
            return Err("paint.fill: this command is for Pixel paint only".into());
        }
        options.validate()?;
        if !self.is_active() {
            return Err("there are no paint layers; run paint.unwrap first".into());
        }
        let resolution = self.resolution;
        let res = resolution as usize;
        let texels = res * res;
        let mask = match options.uv {
            Some(uv) => {
                let x = (uv[0] * resolution as f32).floor() as i32;
                let y = (uv[1] * resolution as f32).floor() as i32;
                if x < 0 || y < 0 || x >= resolution as i32 || y >= resolution as i32 {
                    return Err("the fill point is outside the texture".into());
                }
                let start = y as usize * res + x as usize;
                if self.coverage[start] == 0 {
                    return Err("the fill point is not on a UV island".into());
                }
                let mut mask = vec![false; texels];
                let mut queue = VecDeque::new();
                mask[start] = true;
                queue.push_back(start);
                while let Some(index) = queue.pop_front() {
                    let x = index % res;
                    let y = index / res;
                    let mut push = |nx: usize, ny: usize| {
                        let next = ny * res + nx;
                        if !mask[next] && self.coverage[next] != 0 {
                            mask[next] = true;
                            queue.push_back(next);
                        }
                    };
                    if x > 0 {
                        push(x - 1, y);
                    }
                    if x + 1 < res {
                        push(x + 1, y);
                    }
                    if y > 0 {
                        push(x, y - 1);
                    }
                    if y + 1 < res {
                        push(x, y + 1);
                    }
                }
                mask
            }
            None => self.coverage.iter().map(|value| *value != 0).collect(),
        };
        let layer = &mut self.channels[options.channel.index()].layers[options.layer];
        if options.erase && layer.is_empty() {
            return Ok(0);
        }
        let was_empty = layer.is_empty();
        let mut painted = layer.painted;
        let pixels = layer.writable(resolution);
        let target = if options.erase {
            [0, 0, 0]
        } else {
            resolved_rgb(
                options.channel,
                options.color,
                options.value,
                options.invert,
            )
        };
        let mut changed = 0usize;
        for (index, inside) in mask.iter().enumerate() {
            if !inside {
                continue;
            }
            let at = index * 4;
            let next = if options.erase {
                [0, 0, 0, 0]
            } else {
                [target[0], target[1], target[2], 255]
            };
            if pixels[at..at + 4] != next {
                let old_alpha = pixels[at + 3];
                pixels[at..at + 4].copy_from_slice(&next);
                if old_alpha == 0 && next[3] > 0 {
                    painted += 1;
                } else if old_alpha > 0 && next[3] == 0 {
                    painted -= 1;
                }
                changed += 1;
            }
        }
        layer.finish_edit(was_empty, changed, painted);
        Ok(changed)
    }

    /// Clear one layer to transparent. Returns true when it had pixels.
    pub fn clear_layer(&mut self, channel: Channel, layer: usize) -> Result<bool, String> {
        if !self.is_active() {
            return Err("there are no paint layers; run paint.unwrap first".into());
        }
        if self.mode == PaintMode::Vector {
            return self.vector.clear_layer(channel, layer);
        }
        let Some(target) = self.channels[channel.index()].layers.get_mut(layer) else {
            return Err(format!("layer must be between 0 and {}", LAYER_COUNT - 1));
        };
        Ok(target.clear())
    }

    /// Clear every layer to transparent or empty.
    pub fn clear_all(&mut self) -> bool {
        let mut changed = self.vector.clear_all();
        for stack in &mut self.channels {
            for layer in &mut stack.layers {
                if layer.clear() {
                    changed = true;
                }
            }
        }
        changed
    }

    /// Mirror one layer across the U or V centre line, keeping the source.
    pub fn mirror(&mut self, channel: Channel, layer: usize, axis_u: bool) -> Result<bool, String> {
        if self.mode == PaintMode::Vector {
            return Err("paint.mirror: this command is for Pixel paint only".into());
        }
        if !self.is_active() {
            return Err("there are no paint layers; run paint.unwrap first".into());
        }
        let resolution = self.resolution;
        let res = resolution as usize;
        let Some(target) = self.channels[channel.index()].layers.get_mut(layer) else {
            return Err(format!("layer must be between 0 and {}", LAYER_COUNT - 1));
        };
        if target.is_empty() {
            return Ok(false);
        }
        let source = target.pixels.clone();
        let mut painted = target.painted;
        let pixels = target.writable(resolution);
        let mut changed = false;
        for y in 0..res {
            for x in 0..res {
                let from = (y * res + x) * 4;
                if source[from + 3] == 0 {
                    continue;
                }
                let (nx, ny) = if axis_u {
                    (res - 1 - x, y)
                } else {
                    (x, res - 1 - y)
                };
                let dest_index = ny * res + nx;
                if self.coverage[dest_index] == 0 {
                    continue;
                }
                let to = dest_index * 4;
                if pixels[to..to + 4] != source[from..from + 4] {
                    let old_alpha = pixels[to + 3];
                    let new_alpha = source[from + 3];
                    pixels[to..to + 4].copy_from_slice(&source[from..from + 4]);
                    if old_alpha == 0 && new_alpha > 0 {
                        painted += 1;
                    } else if old_alpha > 0 && new_alpha == 0 {
                        painted -= 1;
                    }
                    changed = true;
                }
            }
        }
        target.painted = painted;
        Ok(changed)
    }

    /// Change a layer's name, blend mode or opacity.
    pub fn set_layer(
        &mut self,
        channel: Channel,
        layer: usize,
        name: Option<&str>,
        blend: Option<BlendMode>,
        opacity: Option<f32>,
    ) -> Result<(), String> {
        if !self.is_active() {
            return Err("there are no paint layers; run paint.unwrap first".into());
        }
        if let Some(opacity) = opacity
            && !valid_opacity(opacity)
        {
            return Err("layer opacity must be between 0 and 1".into());
        }
        if let Some(name) = name
            && !valid_layer_name(name)
        {
            return Err("layer name must be 1 to 64 characters".into());
        }
        let Some(target) = self.channels[channel.index()].layers.get_mut(layer) else {
            return Err(format!("layer must be between 0 and {}", LAYER_COUNT - 1));
        };
        if let Some(name) = name {
            target.name = name.to_string();
        }
        if let Some(blend) = blend {
            target.blend = blend;
        }
        if let Some(opacity) = opacity {
            target.opacity = opacity;
        }
        Ok(())
    }

    /// Blend every layer of one channel at one texel over the channel default.
    fn blended_pixel(&self, channel: Channel, index: usize, default_rgb: [u8; 3]) -> [u8; 3] {
        let mut rgb = default_rgb;
        for layer in &self.channels[channel.index()].layers {
            if layer.is_empty() || layer.opacity <= 0.0 {
                continue;
            }
            let src = layer.pixel(index);
            let src_alpha = src[3] as f32 / 255.0 * layer.opacity;
            if src_alpha <= 0.0 {
                continue;
            }
            let blended = blend_pixel(layer.blend, rgb, [src[0], src[1], src[2]], default_rgb);
            for slot in 0..3 {
                let value = rgb[slot] as f32 * (1.0 - src_alpha) + blended[slot] as f32 * src_alpha;
                rgb[slot] = value.round().clamp(0.0, 255.0) as u8;
            }
        }
        rgb
    }

    fn map_resolution(&self, requested: u32) -> u32 {
        if self.mode == PaintMode::Vector {
            requested
        } else {
            self.resolution
        }
    }

    fn default_rgba(channel: Channel, resolution: u32) -> Vec<u8> {
        let rgb = channel_default_rgb(channel);
        let mut out = vec![0u8; resolution as usize * resolution as usize * 4];
        for pixel in out.as_chunks_mut::<4>().0 {
            pixel.copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
        out
    }

    /// Cached coverage and 4x4 chart sample masks of the UV layout at
    /// `resolution`, rasterized once and shared by every channel and paint
    /// clone until the UV layout changes.
    fn coverage_with_samples(&self, resolution: u32) -> Result<CoverageAndSamples, String> {
        {
            let cache = self
                .coverage_cache
                .entries
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            if let Some(entry) = cache.get(&resolution)
                && Arc::ptr_eq(&entry.uv, &self.uv)
                && let Some(samples) = &entry.samples
            {
                return Ok((entry.coverage.clone(), samples.clone()));
            }
        }
        let (coverage, samples) = rasterize_coverage_and_samples(&self.uv.layout, resolution)?;
        let coverage = Arc::new(coverage);
        let samples = Arc::new(samples);
        {
            let mut cache = self
                .coverage_cache
                .entries
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            cache.insert(
                resolution,
                CachedCoverage {
                    uv: self.uv.clone(),
                    coverage: coverage.clone(),
                    samples: Some(samples.clone()),
                },
            );
            while cache.len() > 8 {
                let oldest = cache.keys().copied().filter(|key| *key != resolution).min();
                match oldest {
                    Some(key) => {
                        cache.remove(&key);
                    }
                    None => break,
                }
            }
        }
        Ok((coverage, samples))
    }

    /// Which layers of `channel` hold only fully opaque solid shapes. Those
    /// layers resolve the top shape per 4x4 subsample instead of blending in
    /// paint order.
    fn vector_opaque_solid_layers(&self, channel: Channel) -> [bool; LAYER_COUNT] {
        std::array::from_fn(|layer_index| {
            self.vector
                .layer(channel, layer_index)
                .is_none_or(|record| {
                    record.shapes.iter().all(|shape| {
                        shape.opacity <= 0.0
                            || (shape.opacity >= 1.0 && matches!(shape.fill, Fill::Solid(_)))
                    })
                })
        })
    }

    /// Tile lists of one channel for `vector_pixel`'s shape culling.
    fn vector_tiles(&self, channel: Channel, resolution: u32, res: usize) -> Vec<VectorTiles> {
        let grid = res.div_ceil(VECTOR_TILE).max(1);
        (0..LAYER_COUNT)
            .map(|layer_index| {
                vector_tile_shapes(
                    self.vector.layer(channel, layer_index),
                    resolution,
                    res,
                    grid,
                )
            })
            .collect()
    }

    /// RGB of one texel from a channel context, cached coverage and samples.
    fn vector_texel_rgb(
        &self,
        context: &VectorPixelContext<'_>,
        coverage: &[u8],
        sample_coverage: &[u16],
        index: usize,
    ) -> [u8; 3] {
        if coverage[index] == 0 {
            return context.default_rgb;
        }
        let res = context.resolution as usize;
        let x = index % res;
        let y = index / res;
        let uv = [
            (x as f32 + 0.5) / context.resolution as f32,
            (y as f32 + 0.5) / context.resolution as f32,
        ];
        self.vector_pixel(
            context,
            uv,
            sample_coverage[index],
            (y / VECTOR_TILE) * context.grid + x / VECTOR_TILE,
        )
    }

    /// Compare `self` with an earlier Vector paint state. When only shape
    /// geometry, fills or opacity changed in one channel and the UV layout,
    /// resolution and layer stacks stayed the same, report the channel and
    /// the UV bounds around every changed shape so only that region needs a
    /// new composite.
    pub fn vector_change(&self, old: &Paint) -> VectorChange {
        if self.mode != PaintMode::Vector
            || old.mode != PaintMode::Vector
            || !self.is_active()
            || !old.is_active()
            || self.resolution != old.resolution
            || !self.shares_uv(old)
            || self.channels != old.channels
        {
            return VectorChange::Complex;
        }
        let mut changed: Option<(Channel, [f32; 4])> = None;
        for channel in Channel::ALL {
            let mut bounds: Option<[f32; 4]> = None;
            let mut grow = |shape_bounds: [f32; 4]| match &mut bounds {
                Some(current) => {
                    current[0] = current[0].min(shape_bounds[0]);
                    current[1] = current[1].min(shape_bounds[1]);
                    current[2] = current[2].max(shape_bounds[2]);
                    current[3] = current[3].max(shape_bounds[3]);
                }
                None => bounds = Some(shape_bounds),
            };
            for layer in 0..LAYER_COUNT {
                let (Some(new), Some(old)) = (
                    self.vector.layer(channel, layer),
                    old.vector.layer(channel, layer),
                ) else {
                    return VectorChange::Complex;
                };
                if new.shapes == old.shapes {
                    continue;
                }
                // Shape ids increase with paint order, so a merge walk finds
                // every added, removed or edited shape.
                let (mut i, mut j) = (0usize, 0usize);
                while i < old.shapes.len() || j < new.shapes.len() {
                    match (old.shapes.get(i), new.shapes.get(j)) {
                        (Some(a), Some(b)) if a.id == b.id => {
                            if a != b {
                                grow(a.kind.bounds());
                                grow(b.kind.bounds());
                            }
                            i += 1;
                            j += 1;
                        }
                        (Some(a), Some(b)) if a.id < b.id => {
                            grow(a.kind.bounds());
                            i += 1;
                        }
                        (Some(_), Some(b)) => {
                            grow(b.kind.bounds());
                            j += 1;
                        }
                        (Some(a), None) => {
                            grow(a.kind.bounds());
                            i += 1;
                        }
                        (None, Some(b)) => {
                            grow(b.kind.bounds());
                            j += 1;
                        }
                        (None, None) => break,
                    }
                }
            }
            if let Some(bounds) = bounds {
                if changed.is_some() {
                    return VectorChange::Complex;
                }
                changed = Some((channel, bounds));
            }
        }
        match changed {
            Some((channel, bounds)) => VectorChange::Region(channel, bounds),
            None => VectorChange::Unchanged,
        }
    }

    fn vector_pixel(
        &self,
        context: &VectorPixelContext<'_>,
        uv: [f32; 2],
        sample_coverage: u16,
        tile: usize,
    ) -> [u8; 3] {
        // Samples outside the UV chart are background; shape coverage is
        // relative to the samples inside the chart so a chart-edge texel
        // keeps its full paint colour (no channel-default seam).
        let chart_mask = if sample_coverage == 0 {
            u16::MAX
        } else {
            sample_coverage
        };
        let chart_count = chart_mask.count_ones();
        let mut rgb = context.default_rgb;
        for layer_index in 0..LAYER_COUNT {
            let Some(record) = self.vector.layer(context.channel, layer_index) else {
                continue;
            };
            if record.shapes.is_empty() {
                continue;
            }
            let layer = &self.channels[context.channel.index()].layers[layer_index];
            if layer.opacity <= 0.0 {
                continue;
            }
            let layer_tiles = &context.tiles[layer_index];
            let pixel = if context.opaque_solid_layers[layer_index] {
                // Opaque solid shapes: resolve the top shape at each 4x4
                // subsample so adjacent shapes share coverage with no seam.
                // Walk topmost first and stop when every chart sample has a
                // shape, so lower shapes cover only what is still open.
                let mut samples = [[0u8; 3]; 16];
                let mut mask = 0u16;
                for &shape_index in layer_tiles.tiles[tile].iter().rev() {
                    if mask == chart_mask {
                        break;
                    }
                    let shape = &record.shapes[shape_index as usize];
                    if shape.opacity <= 0.0
                        || !pixel_touches(
                            uv,
                            context.resolution,
                            layer_tiles.bounds[shape_index as usize],
                        )
                    {
                        continue;
                    }
                    let hits = shape.sample_mask_at(uv, context.resolution) & chart_mask & !mask;
                    if hits == 0 {
                        continue;
                    }
                    let fill = shape.fill_rgb(uv);
                    let mut bits = hits;
                    while bits != 0 {
                        let sample = bits.trailing_zeros() as usize;
                        samples[sample] = fill;
                        bits &= bits - 1;
                    }
                    mask |= hits;
                }
                let covered = mask.count_ones();
                if covered == 0 {
                    continue;
                }
                let mut sum = [0u32; 3];
                let mut bits = mask;
                while bits != 0 {
                    let sample = bits.trailing_zeros() as usize;
                    for slot in 0..3 {
                        sum[slot] += samples[sample][slot] as u32;
                    }
                    bits &= bits - 1;
                }
                let half = covered / 2;
                [
                    ((sum[0] + half) / covered) as u8,
                    ((sum[1] + half) / covered) as u8,
                    ((sum[2] + half) / covered) as u8,
                    ((covered * 255 + chart_count / 2) / chart_count) as u8,
                ]
            } else {
                let mut pixel = [0u8; 4];
                for &shape_index in &layer_tiles.tiles[tile] {
                    let shape = &record.shapes[shape_index as usize];
                    if shape.opacity <= 0.0
                        || !pixel_touches(
                            uv,
                            context.resolution,
                            layer_tiles.bounds[shape_index as usize],
                        )
                    {
                        continue;
                    }
                    let hits = shape.sample_mask_at(uv, context.resolution) & chart_mask;
                    if hits == 0 {
                        continue;
                    }
                    let coverage = hits.count_ones() as f32 / chart_count as f32;
                    let fill = shape.fill_rgb(uv);
                    over_pixel(&mut pixel, fill, coverage * shape.opacity);
                }
                pixel
            };
            if pixel[3] == 0 {
                continue;
            }
            let src_alpha = pixel[3] as f32 / 255.0 * layer.opacity;
            if src_alpha <= 0.0 {
                continue;
            }
            let blended = blend_pixel(
                layer.blend,
                rgb,
                [pixel[0], pixel[1], pixel[2]],
                context.default_rgb,
            );
            for slot in 0..3 {
                let value = rgb[slot] as f32 * (1.0 - src_alpha) + blended[slot] as f32 * src_alpha;
                rgb[slot] = value.round().clamp(0.0, 255.0) as u8;
            }
        }
        rgb
    }

    fn vector_composite_at(
        &self,
        channel: Channel,
        resolution: u32,
        bleed: bool,
    ) -> Result<Vec<u8>, String> {
        if !self.is_active() {
            return Err("there are no paint layers; run paint.unwrap first".into());
        }
        if resolution == 0 || resolution > VECTOR_MAX_BAKE_RESOLUTION {
            return Err(format!(
                "vector bake resolution must be between {MIN_RESOLUTION} and {VECTOR_MAX_BAKE_RESOLUTION}"
            ));
        }
        let res = resolution as usize;
        let texels = res * res;
        let default_rgb = channel_default_rgb(channel);
        if self.vector.channel_shape_count(channel) == 0 {
            // No shapes: every texel is the channel background and there is
            // nothing to bleed, so the UV coverage mask is not needed.
            let mut out = vec![0u8; texels * 4];
            for pixel in out.as_chunks_mut::<4>().0 {
                pixel.copy_from_slice(&[default_rgb[0], default_rgb[1], default_rgb[2], 255]);
            }
            return Ok(out);
        }
        let (coverage, sample_coverage) = self.coverage_with_samples(resolution)?;
        let grid = res.div_ceil(VECTOR_TILE).max(1);
        let tiles = self.vector_tiles(channel, resolution, res);
        let context = VectorPixelContext {
            channel,
            resolution,
            default_rgb,
            opaque_solid_layers: self.vector_opaque_solid_layers(channel),
            tiles: &tiles,
            grid,
        };
        let mut out = vec![0u8; texels * 4];
        fill_rgba_rect(&mut out, res, (0, 0, res, res), |index| {
            self.vector_texel_rgb(&context, &coverage, &sample_coverage, index)
        });
        if bleed {
            bleed_padding(&mut out, &coverage, res, PADDING_PX as usize);
        }
        Ok(out)
    }

    /// Texel rectangle `(x, y, width, height)` that a Vector edit within UV
    /// `bounds` can change: the touched pixels (one texel of shape tolerance
    /// plus the pixel that holds the bounds edge) grown by `PADDING_PX` on
    /// every side for the bleed. Returns a zero size for non-finite bounds.
    pub fn vector_region_rect(&self, bounds: [f32; 4]) -> (u32, u32, u32, u32) {
        if self.resolution == 0 || bounds.iter().any(|value| !value.is_finite()) {
            return (0, 0, 0, 0);
        }
        let size = self.resolution;
        let res_f = size as f32;
        let bleed = PADDING_PX as i64;
        let edge = |low: f32, high: f32| {
            let last = size as i64 - 1;
            let start = ((low * res_f).floor() as i64)
                .saturating_sub(1 + bleed)
                .clamp(0, last) as u32;
            let end = ((high * res_f).floor() as i64 + 2 + bleed).clamp(0, size as i64) as u32;
            (start, end)
        };
        let (x0, x1) = edge(bounds[0], bounds[2]);
        let (y0, y1) = edge(bounds[1], bounds[3]);
        if x1 <= x0 || y1 <= y0 {
            return (0, 0, 0, 0);
        }
        (x0, y0, x1 - x0, y1 - y0)
    }

    /// Composite one channel of unwrapped Vector paint in the texel rectangle
    /// `[x, x + width) x [y, y + height)` at paint resolution. The bytes equal
    /// [`Paint::composite`] in that rectangle, including island padding bled
    /// from covered texels just outside it. Returns `None` when the paint is
    /// not unwrapped Vector paint or the rectangle is empty or outside the
    /// texture.
    pub fn composite_region_rgba(
        &self,
        channel: Channel,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    ) -> Option<Vec<u8>> {
        if !self.is_unwrapped_vector() || width == 0 || height == 0 {
            return None;
        }
        let resolution = self.resolution;
        let res = resolution as usize;
        let x0 = x as usize;
        let y0 = y as usize;
        let w = width as usize;
        let h = height as usize;
        if x0 >= res || y0 >= res || x0 + w > res || y0 + h > res {
            return None;
        }
        let default_rgb = channel_default_rgb(channel);
        let mut out = vec![0u8; w * h * 4];
        if self.vector.channel_shape_count(channel) == 0 {
            for pixel in out.as_chunks_mut::<4>().0 {
                pixel.copy_from_slice(&[default_rgb[0], default_rgb[1], default_rgb[2], 255]);
            }
            return Some(out);
        }
        let (coverage, sample_coverage) = self.coverage_with_samples(resolution).ok()?;
        let grid = res.div_ceil(VECTOR_TILE).max(1);
        let tiles = self.vector_tiles(channel, resolution, res);
        let context = VectorPixelContext {
            channel,
            resolution,
            default_rgb,
            opaque_solid_layers: self.vector_opaque_solid_layers(channel),
            tiles: &tiles,
            grid,
        };
        // Expand by the bleed radius so the padding matches a full composite:
        // a covered texel outside the expanded rectangle is more than PADDING_PX
        // steps from every texel inside the requested rectangle.
        let pad = PADDING_PX as usize;
        let ex0 = x0.saturating_sub(pad);
        let ey0 = y0.saturating_sub(pad);
        let ex1 = (x0 + w + pad).min(res);
        let ey1 = (y0 + h + pad).min(res);
        let ew = ex1 - ex0;
        let eh = ey1 - ey0;
        let mut expanded = vec![0u8; ew * eh * 4];
        fill_rgba_rect(&mut expanded, res, (ex0, ey0, ew, eh), |index| {
            self.vector_texel_rgb(&context, &coverage, &sample_coverage, index)
        });
        bleed_padding_region(&mut expanded, &coverage, res, ex0, ey0, ew, eh, pad);
        for row in 0..h {
            let src = ((y0 + row - ey0) * ew + (x0 - ex0)) * 4;
            let dst = row * w * 4;
            out[dst..dst + w * 4].copy_from_slice(&expanded[src..src + w * 4]);
        }
        Some(out)
    }

    pub(crate) fn composite_checked(
        &self,
        channel: Channel,
        resolution: u32,
    ) -> Result<Vec<u8>, String> {
        if self.mode == PaintMode::Vector {
            return self.vector_composite_at(channel, resolution, true);
        }
        let res = self.resolution as usize;
        let texels = res * res;
        let mut out = vec![0u8; texels * 4];
        let default_rgb = channel_default_rgb(channel);
        // Hoist the active layers out of the per-texel loop; most channels
        // leave several of their layers empty.
        let layers: Vec<(BlendMode, f32, &[u8])> = self.channels[channel.index()]
            .layers
            .iter()
            .filter(|layer| !layer.is_empty() && layer.opacity > 0.0)
            .map(|layer| (layer.blend, layer.opacity, layer.pixels.as_slice()))
            .collect();
        let coverage = &self.coverage;
        for index in 0..texels {
            let rgb = if layers.is_empty() || coverage.get(index).copied().unwrap_or(0) == 0 {
                default_rgb
            } else {
                let mut rgb = default_rgb;
                for &(blend, opacity, pixels) in &layers {
                    let at = index * 4;
                    let src_alpha = pixels[at + 3] as f32 / 255.0 * opacity;
                    if src_alpha <= 0.0 {
                        continue;
                    }
                    let src = [pixels[at], pixels[at + 1], pixels[at + 2]];
                    let blended = blend_pixel(blend, rgb, src, default_rgb);
                    for slot in 0..3 {
                        let value =
                            rgb[slot] as f32 * (1.0 - src_alpha) + blended[slot] as f32 * src_alpha;
                        rgb[slot] = value.round().clamp(0.0, 255.0) as u8;
                    }
                }
                rgb
            };
            let at = index * 4;
            out[at] = rgb[0];
            out[at + 1] = rgb[1];
            out[at + 2] = rgb[2];
            out[at + 3] = 255;
        }
        if texels > 0 {
            bleed_padding(&mut out, &self.coverage, res, PADDING_PX as usize);
        }
        Ok(out)
    }

    /// Composite one channel into RGBA8, with island padding bled outward.
    pub fn composite(&self, channel: Channel) -> Vec<u8> {
        self.composite_checked(channel, self.resolution)
            .unwrap_or_else(|_| Self::default_rgba(channel, self.resolution))
    }

    /// RGB of the texel that `uv` falls in at paint resolution, for colour
    /// picks. Same values as the composite at that texel (uncovered Vector
    /// texels give the channel background; island padding is not applied),
    /// without compositing the whole channel. Gives the channel background
    /// when there is no paint.
    pub fn texel_rgb(&self, channel: Channel, uv: [f32; 2]) -> Option<[u8; 3]> {
        let default_rgb = channel_default_rgb(channel);
        if !self.is_active() || self.resolution == 0 {
            return Some(default_rgb);
        }
        let resolution = self.resolution;
        let res = resolution as usize;
        let x = ((uv[0] * resolution as f32).floor() as i64).clamp(0, res as i64 - 1) as usize;
        let y = ((uv[1] * resolution as f32).floor() as i64).clamp(0, res as i64 - 1) as usize;
        if self.mode != PaintMode::Vector {
            return Some(self.blended_pixel(channel, y * res + x, default_rgb));
        }
        let center = [
            (x as f32 + 0.5) / resolution as f32,
            (y as f32 + 0.5) / resolution as f32,
        ];
        let (covered, sample_mask) =
            vector_texel_coverage(&self.uv, center, resolution).unwrap_or((false, 0));
        if !covered {
            return Some(default_rgb);
        }
        let grid = res.div_ceil(VECTOR_TILE).max(1);
        let tiles = self.vector_tiles(channel, resolution, res);
        let context = VectorPixelContext {
            channel,
            resolution,
            default_rgb,
            opaque_solid_layers: self.vector_opaque_solid_layers(channel),
            tiles: &tiles,
            grid,
        };
        let tile = (y / VECTOR_TILE) * grid + x / VECTOR_TILE;
        Some(self.vector_pixel(&context, center, sample_mask, tile))
    }

    /// Composite one channel at a smaller preview side for the UV Editor.
    /// Each preview pixel samples one source texel through the same layer
    /// blend math; the padding pass is skipped and empty texels show the
    /// channel background.
    pub fn preview_rgba(&self, channel: Channel, side: u32) -> Vec<u8> {
        if !self.is_active() {
            return Vec::new();
        }
        let side = side.clamp(1, self.resolution);
        if self.mode == PaintMode::Vector {
            return self
                .vector_composite_at(channel, side, false)
                .unwrap_or_else(|_| Self::default_rgba(channel, side));
        }
        let resolution = self.resolution;
        let res = resolution as usize;
        let side = side as usize;
        let mut out = vec![0u8; side * side * 4];
        let default_rgb = channel_default_rgb(channel);
        let layers: Vec<(BlendMode, f32, &[u8])> = self.channels[channel.index()]
            .layers
            .iter()
            .filter(|layer| !layer.is_empty() && layer.opacity > 0.0)
            .map(|layer| (layer.blend, layer.opacity, layer.pixels.as_slice()))
            .collect();
        let sample = |target: usize| -> usize {
            if side == res {
                target
            } else {
                (((target as f32 + 0.5) * resolution as f32 / side as f32).floor() as usize)
                    .min(res - 1)
            }
        };
        for y in 0..side {
            let sy = sample(y);
            for x in 0..side {
                let sx = sample(x);
                let index = sy * res + sx;
                let rgb = if layers.is_empty() || self.coverage[index] == 0 {
                    default_rgb
                } else {
                    let mut rgb = default_rgb;
                    for &(blend, opacity, pixels) in &layers {
                        let at = index * 4;
                        let src_alpha = pixels[at + 3] as f32 / 255.0 * opacity;
                        if src_alpha <= 0.0 {
                            continue;
                        }
                        let src = [pixels[at], pixels[at + 1], pixels[at + 2]];
                        let blended = blend_pixel(blend, rgb, src, default_rgb);
                        for slot in 0..3 {
                            let value = rgb[slot] as f32 * (1.0 - src_alpha)
                                + blended[slot] as f32 * src_alpha;
                            rgb[slot] = value.round().clamp(0.0, 255.0) as u8;
                        }
                    }
                    rgb
                };
                let at = (y * side + x) * 4;
                out[at] = rgb[0];
                out[at + 1] = rgb[1];
                out[at + 2] = rgb[2];
                out[at + 3] = 255;
            }
        }
        out
    }

    /// A smaller copy of this Vector paint for live GUI previews. The copy
    /// keeps the UV layout, layer metadata and shapes, and has its own
    /// coverage mask at `resolution`. Fails for paint that is not unwrapped
    /// Vector paint.
    pub fn vector_preview_at(&self, resolution: u32) -> Result<Self, String> {
        if !self.is_unwrapped_vector() {
            return Err("vector preview needs unwrapped Vector paint".into());
        }
        let resolution = resolution.clamp(MIN_RESOLUTION, self.resolution);
        let coverage = if resolution == self.resolution {
            self.coverage.clone()
        } else {
            coverage_mask(rasterize_coverage_from_uv(&self.uv.layout, resolution)?)
        };
        Ok(Self {
            mode: self.mode,
            resolution,
            uv: self.uv.clone(),
            channels: self.channels.clone(),
            vector: self.vector.clone(),
            coverage,
            coverage_cache: self.coverage_cache.clone(),
        })
    }

    /// Base colour composite as RGBA8 sRGB.
    pub fn base_rgba(&self) -> Vec<u8> {
        self.composite(Channel::Base)
    }

    fn pack_channels(&self, channels: [Option<Channel>; 4]) -> Vec<u8> {
        let maps = channels.map(|channel| channel.map(|channel| self.composite(channel)));
        let len = maps.iter().flatten().next().map_or(0, |map| map.len());
        let mut out = vec![255u8; len];
        for index in 0..len / 4 {
            let at = index * 4;
            for (slot, map) in maps.iter().enumerate() {
                if let Some(map) = map {
                    out[at + slot] = map[at];
                }
            }
        }
        out
    }

    /// Surface composite: R roughness, G metalness, B height, A occlusion.
    pub fn surface_rgba(&self) -> Vec<u8> {
        self.pack_channels([
            Some(Channel::Roughness),
            Some(Channel::Metalness),
            Some(Channel::Height),
            Some(Channel::Occlusion),
        ])
    }

    /// Tangent-space normal map baked from the height channel, with padding.
    ///
    /// Uses the glTF/OpenGL convention: +X is right and +Y is up in the
    /// image. Image rows run down, so a height that rises downward tilts the
    /// normal up (green above 128).
    pub(crate) fn normal_checked(&self, resolution: u32) -> Result<Vec<u8>, String> {
        let resolution = self.map_resolution(resolution);
        let res = resolution as usize;
        if res == 0 {
            return Ok(Vec::new());
        }
        let height = self.composite_checked(Channel::Height, resolution)?;
        let mut out = vec![0u8; res * res * 4];
        let sample = |x: i32, y: i32| -> f32 {
            let x = x.clamp(0, res as i32 - 1) as usize;
            let y = y.clamp(0, res as i32 - 1) as usize;
            height[(y * res + x) * 4] as f32 / 255.0
        };
        for y in 0..res {
            for x in 0..res {
                let dx = (sample(x as i32 + 1, y as i32) - sample(x as i32 - 1, y as i32)) * 0.5;
                let dy = (sample(x as i32, y as i32 + 1) - sample(x as i32, y as i32 - 1)) * 0.5;
                let normal =
                    Vec3::new(-dx * NORMAL_STRENGTH, dy * NORMAL_STRENGTH, 1.0).normalize_or_zero();
                let at = (y * res + x) * 4;
                out[at] = ((normal.x * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                out[at + 1] = ((normal.y * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                out[at + 2] = ((normal.z * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
                out[at + 3] = 255;
            }
        }
        Ok(out)
    }

    pub fn normal_rgba(&self) -> Vec<u8> {
        self.normal_checked(self.resolution).unwrap_or_else(|_| {
            let res = self.resolution as usize;
            let mut out = vec![0u8; res * res * 4];
            for pixel in out.as_chunks_mut::<4>().0 {
                pixel.copy_from_slice(&[128, 128, 255, 255]);
            }
            out
        })
    }

    pub(crate) fn metallic_roughness_checked(&self, resolution: u32) -> Result<Vec<u8>, String> {
        let resolution = self.map_resolution(resolution);
        let roughness = self.composite_checked(Channel::Roughness, resolution)?;
        let metalness = self.composite_checked(Channel::Metalness, resolution)?;
        let len = roughness.len().min(metalness.len());
        let mut out = vec![255u8; len];
        for index in 0..len / 4 {
            let at = index * 4;
            out[at + 1] = roughness[at];
            out[at + 2] = metalness[at];
            out[at + 3] = 255;
        }
        Ok(out)
    }

    /// Metallic-roughness texture: R 255, G roughness, B metalness, A 255.
    pub fn metallic_roughness_rgba(&self) -> Vec<u8> {
        self.metallic_roughness_checked(self.resolution)
            .unwrap_or_else(|_| {
                vec![255u8; self.resolution as usize * self.resolution as usize * 4]
            })
    }

    /// Metadata for `doc.json`; pixels are stored separately as PNG entries.
    pub fn to_meta(&self) -> PaintMeta {
        let channels = (0..CHANNEL_COUNT)
            .map(|channel_index| {
                let channel = Channel::ALL[channel_index];
                ChannelMeta {
                    layers: (0..LAYER_COUNT)
                        .map(|layer_index| {
                            let layer = &self.channels[channel_index].layers[layer_index];
                            LayerMeta {
                                name: layer.name.clone(),
                                blend: layer.blend,
                                opacity: layer.opacity,
                                texture: (self.mode != PaintMode::Vector && !layer.is_empty())
                                    .then(|| format!("tex/{}/{}.png", channel.name(), layer_index)),
                            }
                        })
                        .collect(),
                }
            })
            .collect();
        PaintMeta {
            resolution: self.resolution,
            uv: self.uv.layout.clone(),
            channels,
        }
    }

    /// PNG entry for one layer, or `None` when the layer is empty.
    pub(crate) fn layer_png(
        &self,
        channel: Channel,
        layer_index: usize,
    ) -> Result<Option<(String, Vec<u8>)>, String> {
        let Some(layer) = self.layer(channel, layer_index) else {
            return Ok(None);
        };
        if layer.is_empty() {
            return Ok(None);
        }
        let name = format!("tex/{}/{}.png", channel.name(), layer_index);
        let png = encode_png_rgba(self.resolution, self.resolution, &layer.pixels)?;
        Ok(Some((name, png)))
    }

    /// PNG entries for the layer bitmaps referenced by [`Self::to_meta`].
    pub fn layer_pngs(&self) -> Result<Vec<(String, Vec<u8>)>, String> {
        let mut out = Vec::new();
        for channel in Channel::ALL {
            for layer_index in 0..LAYER_COUNT {
                if let Some(entry) = self.layer_png(channel, layer_index)? {
                    out.push(entry);
                }
            }
        }
        Ok(out)
    }

    /// Rebuild a paint state from metadata and PNG entries.
    pub fn from_meta(
        meta: &PaintMeta,
        textures: &HashMap<String, Vec<u8>>,
    ) -> Result<Self, String> {
        if !(MIN_RESOLUTION..=MAX_RESOLUTION).contains(&meta.resolution) {
            return Err(format!(
                "paint resolution {} is outside {MIN_RESOLUTION}..={MAX_RESOLUTION}",
                meta.resolution
            ));
        }
        if meta.channels.len() != CHANNEL_COUNT && meta.channels.len() != LEGACY_CHANNEL_COUNT {
            return Err(format!(
                "paint metadata needs {CHANNEL_COUNT} channels (or {LEGACY_CHANNEL_COUNT} for older files), got {}",
                meta.channels.len()
            ));
        }
        let expected = (meta.resolution as usize) * (meta.resolution as usize) * 4;
        let mut channels: [ChannelStack; CHANNEL_COUNT] =
            std::array::from_fn(|_| ChannelStack::new());
        for (channel_index, channel_meta) in meta.channels.iter().enumerate() {
            if channel_meta.layers.len() != LAYER_COUNT {
                return Err(format!(
                    "paint channel {channel_index} needs {LAYER_COUNT} layers, got {}",
                    channel_meta.layers.len()
                ));
            }
            for (layer_index, layer_meta) in channel_meta.layers.iter().enumerate() {
                if !valid_layer_name(&layer_meta.name) {
                    return Err(format!(
                        "paint layer {layer_index} of channel {channel_index} has a name that is not 1 to 64 characters"
                    ));
                }
                if !valid_opacity(layer_meta.opacity) {
                    return Err(format!(
                        "paint layer {layer_index} of channel {channel_index} has opacity outside 0..=1"
                    ));
                }
                let pixels = match &layer_meta.texture {
                    Some(name) => {
                        let bytes = textures
                            .get(name)
                            .ok_or_else(|| format!("paint texture {name} is missing"))?;
                        let (width, height, rgba) = decode_png_rgba(bytes)?;
                        if width != meta.resolution || height != meta.resolution {
                            return Err(format!(
                                "paint texture {name} is {width}x{height}, expected {}x{}",
                                meta.resolution, meta.resolution
                            ));
                        }
                        if rgba.len() != expected {
                            return Err(format!("paint texture {name} has the wrong size"));
                        }
                        Arc::new(rgba)
                    }
                    None => Arc::new(Vec::new()),
                };
                let painted = pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|px| px[3] > 0)
                    .count();
                channels[channel_index].layers[layer_index] = Layer {
                    name: layer_meta.name.clone(),
                    blend: layer_meta.blend,
                    opacity: layer_meta.opacity,
                    pixels,
                    painted,
                };
            }
        }
        let coverage = rasterize_coverage_from_uv(&meta.uv, meta.resolution)?;
        Ok(Self {
            mode: PaintMode::Pixel,
            resolution: meta.resolution,
            uv: shared_uv(meta.uv.clone()),
            channels,
            vector: VectorPaint::new(),
            coverage: coverage_mask(coverage),
            coverage_cache: Arc::new(CoverageCache::default()),
        })
    }

    /// Rebuild a Vector paint state from metadata and its parsed source.
    pub fn from_vector_meta(meta: &PaintMeta, vector: VectorPaint) -> Result<Self, String> {
        if !(MIN_RESOLUTION..=MAX_RESOLUTION).contains(&meta.resolution) {
            return Err(format!(
                "paint resolution {} is outside {MIN_RESOLUTION}..={MAX_RESOLUTION}",
                meta.resolution
            ));
        }
        if meta.channels.len() != CHANNEL_COUNT {
            return Err(format!(
                "vector paint metadata needs {CHANNEL_COUNT} channels, got {}",
                meta.channels.len()
            ));
        }
        let mut channels: [ChannelStack; CHANNEL_COUNT] =
            std::array::from_fn(|_| ChannelStack::new());
        for (channel_index, channel_meta) in meta.channels.iter().enumerate() {
            if channel_meta.layers.len() != LAYER_COUNT {
                return Err(format!(
                    "paint channel {channel_index} needs {LAYER_COUNT} layers, got {}",
                    channel_meta.layers.len()
                ));
            }
            for (layer_index, layer_meta) in channel_meta.layers.iter().enumerate() {
                if layer_meta.texture.is_some() {
                    return Err(format!(
                        "vector paint layer {layer_index} of channel {channel_index} must not have a texture"
                    ));
                }
                if !valid_layer_name(&layer_meta.name) {
                    return Err(format!(
                        "paint layer {layer_index} of channel {channel_index} has a name that is not 1 to 64 characters"
                    ));
                }
                if !valid_opacity(layer_meta.opacity) {
                    return Err(format!(
                        "paint layer {layer_index} of channel {channel_index} has opacity outside 0..=1"
                    ));
                }
                channels[channel_index].layers[layer_index] = Layer {
                    name: layer_meta.name.clone(),
                    blend: layer_meta.blend,
                    opacity: layer_meta.opacity,
                    pixels: Arc::new(Vec::new()),
                    painted: 0,
                };
            }
        }
        vector.validate()?;
        let coverage = rasterize_coverage_from_uv(&meta.uv, meta.resolution)?;
        Ok(Self {
            mode: PaintMode::Vector,
            resolution: meta.resolution,
            uv: shared_uv(meta.uv.clone()),
            channels,
            vector,
            coverage: coverage_mask(coverage),
            coverage_cache: Arc::new(CoverageCache::default()),
        })
    }
}

fn over_pixel(pixel: &mut [u8], src: [u8; 3], alpha: f32) -> bool {
    let src_alpha = alpha.clamp(0.0, 1.0);
    if src_alpha <= 0.0 {
        return false;
    }
    let dst_alpha = pixel[3] as f32 / 255.0;
    let out_alpha = src_alpha + dst_alpha * (1.0 - src_alpha);
    if out_alpha <= 0.0 {
        return false;
    }
    let mut next = [0u8; 4];
    for slot in 0..3 {
        let value = (src[slot] as f32 * src_alpha
            + pixel[slot] as f32 * dst_alpha * (1.0 - src_alpha))
            / out_alpha;
        next[slot] = value.round().clamp(0.0, 255.0) as u8;
    }
    next[3] = (out_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
    if pixel == next {
        false
    } else {
        pixel.copy_from_slice(&next);
        true
    }
}

fn blend_pixel(mode: BlendMode, dst: [u8; 3], src: [u8; 3], default: [u8; 3]) -> [u8; 3] {
    let mut out = [0u8; 3];
    for slot in 0..3 {
        let d = dst[slot] as f32 / 255.0;
        let s = src[slot] as f32 / 255.0;
        let value = match mode {
            BlendMode::Normal => s,
            BlendMode::Multiply => d * s,
            BlendMode::Add => (d + s).min(1.0),
            BlendMode::Overlay => {
                if d < 0.5 {
                    2.0 * d * s
                } else {
                    1.0 - 2.0 * (1.0 - d) * (1.0 - s)
                }
            }
            BlendMode::Erase => default[slot] as f32 / 255.0,
        };
        out[slot] = (value * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    out
}

/// Bleed covered texels outward into uncovered texels by `passes` pixels.
/// Each pass averages the known 8-neighbours of the previous pass, so one
/// pass spreads colours by one texel. Only the frontier of uncovered texels
/// beside known texels is visited after the first scan.
fn bleed_padding(pixels: &mut [u8], coverage: &[u8], res: usize, passes: usize) {
    let texels = res * res;
    if texels == 0 {
        return;
    }
    let mut known: Vec<bool> = coverage.iter().map(|value| *value != 0).collect();
    let known_count = known.iter().filter(|value| **value).count();
    let mut queued = vec![false; texels];
    let mut frontier: Vec<usize> = Vec::new();
    // Scan whichever side of the coverage edge is smaller.
    let scan_known = known_count <= texels - known_count;
    for y in 0..res {
        for x in 0..res {
            let index = y * res + x;
            if known[index] != scan_known {
                continue;
            }
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(res - 1);
            let y0 = y.saturating_sub(1);
            let y1 = (y + 1).min(res - 1);
            for ny in y0..=y1 {
                let row = ny * res;
                for nx in x0..=x1 {
                    let neighbor = row + nx;
                    if known[neighbor] == scan_known {
                        continue;
                    }
                    let target = if scan_known { neighbor } else { index };
                    if !queued[target] {
                        queued[target] = true;
                        frontier.push(target);
                    }
                }
            }
        }
    }
    let mut updates: Vec<(usize, [u8; 3])> = Vec::new();
    let mut next: Vec<usize> = Vec::new();
    for _ in 0..passes {
        if frontier.is_empty() {
            break;
        }
        updates.clear();
        for &index in &frontier {
            queued[index] = false;
            let x = index % res;
            let y = index / res;
            let mut sum = [0u32; 3];
            let mut count = 0u32;
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= res as i32 || ny >= res as i32 {
                        continue;
                    }
                    let neighbor = ny as usize * res + nx as usize;
                    if !known[neighbor] {
                        continue;
                    }
                    let at = neighbor * 4;
                    sum[0] += pixels[at] as u32;
                    sum[1] += pixels[at + 1] as u32;
                    sum[2] += pixels[at + 2] as u32;
                    count += 1;
                }
            }
            if let (Some(r), Some(g), Some(b)) = (
                sum[0].checked_div(count),
                sum[1].checked_div(count),
                sum[2].checked_div(count),
            ) {
                updates.push((index, [r as u8, g as u8, b as u8]));
            }
        }
        next.clear();
        for (index, rgb) in &updates {
            let at = index * 4;
            pixels[at] = rgb[0];
            pixels[at + 1] = rgb[1];
            pixels[at + 2] = rgb[2];
            known[*index] = true;
        }
        for &(index, _) in &updates {
            let x = index % res;
            let y = index / res;
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(res - 1);
            let y0 = y.saturating_sub(1);
            let y1 = (y + 1).min(res - 1);
            for ny in y0..=y1 {
                let row = ny * res;
                for nx in x0..=x1 {
                    let neighbor = row + nx;
                    if !known[neighbor] && !queued[neighbor] {
                        queued[neighbor] = true;
                        next.push(neighbor);
                    }
                }
            }
        }
        std::mem::swap(&mut frontier, &mut next);
    }
}

/// Coverage flag and 4x4 chart sample mask of one texel from the UV faces,
/// with the same tests as `rasterize_uv_faces`. Texels that only the
/// thin-triangle centroid fallback marks are not reported as covered.
fn vector_texel_coverage(
    uv: &UvLayout,
    center: [f32; 2],
    resolution: u32,
) -> Result<(bool, u16), String> {
    let step = 1.0 / resolution as f32;
    let mut covered = false;
    let mut mask = 0u16;
    for face in &uv.faces {
        if face.len() < 3 {
            continue;
        }
        let corners: Vec<u32> = (0..face.len() as u32).collect();
        let points: Vec<Vec3> = face.iter().map(|uv| Vec3::new(uv[0], uv[1], 0.0)).collect();
        let mut tris = Vec::new();
        triangulate::triangulate_into(&points, &corners, &mut tris)
            .map_err(|error| format!("cannot sample UV face: {error}"))?;
        for tri in tris {
            let a = face[tri[0] as usize];
            let b = face[tri[1] as usize];
            let c = face[tri[2] as usize];
            let denom = edge2(a, b, c);
            if denom.abs() < 1e-12 {
                continue;
            }
            let w0 = edge2(b, c, center) / denom;
            let w1 = edge2(c, a, center) / denom;
            let w2 = 1.0 - w0 - w1;
            if w0 >= -1e-5 && w1 >= -1e-5 && w2 >= -1e-5 {
                covered = true;
            }
            for (sy, &offset_y) in vector::SAMPLE_OFFSETS.iter().enumerate() {
                for (sx, &offset_x) in vector::SAMPLE_OFFSETS.iter().enumerate() {
                    let p = [center[0] + offset_x * step, center[1] + offset_y * step];
                    let s0 = edge2(b, c, p) / denom;
                    let s1 = edge2(c, a, p) / denom;
                    let s2 = 1.0 - s0 - s1;
                    if s0 > 1e-5 && s1 > 1e-5 && s2 > 1e-5 {
                        mask |= 1 << (sy * 4 + sx);
                    }
                }
            }
        }
    }
    Ok((covered, mask))
}

/// Rasterize the UV layout into per-texel coverage. With `samples`, also
/// return the bit mask of the 4x4 subsamples inside the chart for each texel
/// (same sample grid as `Shape::sample_mask_at`).
/// Mark the texels and 4x4 subsample masks that `faces` cover in `coverage`
/// and `masks`. Returns true when at least one texel was marked.
fn rasterize_uv_faces(
    faces: &[Vec<[f32; 2]>],
    samples: bool,
    resolution: u32,
    coverage: &mut [u8],
    masks: &mut [u16],
) -> Result<bool, String> {
    let res = resolution as usize;
    let res_f = resolution as f32;
    let step = 1.0 / res_f;
    let mut any = false;
    for face in faces {
        if face.len() < 3 {
            continue;
        }
        let corners: Vec<u32> = (0..face.len() as u32).collect();
        let points: Vec<Vec3> = face.iter().map(|uv| Vec3::new(uv[0], uv[1], 0.0)).collect();
        let mut tris = Vec::new();
        triangulate::triangulate_into(&points, &corners, &mut tris)
            .map_err(|error| format!("cannot rasterize UV face: {error}"))?;
        for tri in tris {
            let a = face[tri[0] as usize];
            let b = face[tri[1] as usize];
            let c = face[tri[2] as usize];
            let denom = edge2(a, b, c);
            let min_x = (a[0].min(b[0]).min(c[0]) * res_f).floor().max(0.0) as i32;
            let max_x = (a[0].max(b[0]).max(c[0]) * res_f).ceil().min(res_f - 1.0) as i32;
            let min_y = (a[1].min(b[1]).min(c[1]) * res_f).floor().max(0.0) as i32;
            let max_y = (a[1].max(b[1]).max(c[1]) * res_f).ceil().min(res_f - 1.0) as i32;
            let mut marked = false;
            if denom.abs() >= 1e-12 && min_x <= max_x && min_y <= max_y {
                for y in min_y..=max_y {
                    let cy = (y as f32 + 0.5) * step;
                    for x in min_x..=max_x {
                        let cx = (x as f32 + 0.5) * step;
                        let index = y as usize * res + x as usize;
                        let p = [cx, cy];
                        let w0 = edge2(b, c, p) / denom;
                        let w1 = edge2(c, a, p) / denom;
                        let w2 = 1.0 - w0 - w1;
                        if w0 >= -1e-5 && w1 >= -1e-5 && w2 >= -1e-5 {
                            coverage[index] = 1;
                            marked = true;
                            any = true;
                        }
                        if samples {
                            let mut mask = 0u16;
                            for (sy, &offset_y) in vector::SAMPLE_OFFSETS.iter().enumerate() {
                                let sample_v = cy + offset_y * step;
                                for (sx, &offset_x) in vector::SAMPLE_OFFSETS.iter().enumerate() {
                                    let sample_u = cx + offset_x * step;
                                    let p = [sample_u, sample_v];
                                    let s0 = edge2(b, c, p) / denom;
                                    let s1 = edge2(c, a, p) / denom;
                                    let s2 = 1.0 - s0 - s1;
                                    // Stay just inside the triangle so chart samples are
                                    // never counted where the face polygons miss them.
                                    if s0 > 1e-5 && s1 > 1e-5 && s2 > 1e-5 {
                                        mask |= 1 << (sy * 4 + sx);
                                    }
                                }
                            }
                            masks[index] |= mask;
                        }
                    }
                }
            }
            if !marked {
                let cx = (a[0] + b[0] + c[0]) / 3.0;
                let cy = (a[1] + b[1] + c[1]) / 3.0;
                let x = (cx * res_f).floor() as i32;
                let y = (cy * res_f).floor() as i32;
                if x >= 0 && y >= 0 && x < resolution as i32 && y < resolution as i32 {
                    coverage[y as usize * res + x as usize] = 1;
                    any = true;
                }
            }
        }
    }
    Ok(any)
}

fn rasterize_uv_coverage(
    uv: &UvLayout,
    resolution: u32,
    samples: bool,
) -> Result<(Vec<u8>, Vec<u16>), String> {
    let texels = resolution as usize * resolution as usize;
    let mut coverage = vec![0u8; texels];
    let mut masks = if samples {
        vec![0u16; texels]
    } else {
        Vec::new()
    };
    // Native builds scan face chunks on scoped threads, each into its own
    // coverage and mask buffers. Merging with OR gives the same result as the
    // single-threaded scan.
    #[cfg(not(target_arch = "wasm32"))]
    {
        let workers = std::thread::available_parallelism()
            .map_or(1, |count| count.get())
            .clamp(1, 16)
            .min(uv.faces.len().max(1));
        if workers > 1 && texels > 0 {
            let chunk = uv.faces.len().div_ceil(workers);
            let parts = std::thread::scope(|scope| {
                let handles: Vec<_> = uv
                    .faces
                    .chunks(chunk)
                    .map(|faces| {
                        scope.spawn(move || {
                            let mut coverage = vec![0u8; texels];
                            let mut masks = if samples {
                                vec![0u16; texels]
                            } else {
                                Vec::new()
                            };
                            let any = rasterize_uv_faces(
                                faces,
                                samples,
                                resolution,
                                &mut coverage,
                                &mut masks,
                            )?;
                            Ok::<_, String>((coverage, masks, any))
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|handle| {
                        handle
                            .join()
                            .unwrap_or_else(|_| Err("the UV coverage worker stopped".into()))
                    })
                    .collect::<Result<Vec<_>, String>>()
            });
            let mut any = false;
            for (part_coverage, part_masks, part_any) in parts? {
                any |= part_any;
                for (slot, &value) in coverage.iter_mut().zip(part_coverage.iter()) {
                    *slot |= value;
                }
                for (slot, &value) in masks.iter_mut().zip(part_masks.iter()) {
                    *slot |= value;
                }
            }
            if !any {
                return Err("the UV layout covers no texels".into());
            }
            return Ok((coverage, masks));
        }
    }
    let any = rasterize_uv_faces(&uv.faces, samples, resolution, &mut coverage, &mut masks)?;
    if !any {
        return Err("the UV layout covers no texels".into());
    }
    Ok((coverage, masks))
}

fn rasterize_coverage_from_uv(uv: &UvLayout, resolution: u32) -> Result<Vec<u8>, String> {
    rasterize_uv_coverage(uv, resolution, false).map(|(coverage, _)| coverage)
}

fn rasterize_coverage_and_samples(
    uv: &UvLayout,
    resolution: u32,
) -> Result<(Vec<u8>, Vec<u16>), String> {
    rasterize_uv_coverage(uv, resolution, true)
}

fn edge2(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

/// Encode RGBA8 pixels as a PNG byte vector.
pub fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    if rgba.len() != width as usize * height as usize * 4 {
        return Err("PNG pixel buffer has the wrong size".into());
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|error| format!("cannot write PNG header: {error}"))?;
        writer
            .write_image_data(rgba)
            .map_err(|error| format!("cannot write PNG pixels: {error}"))?;
    }
    Ok(out)
}

/// Texel edge of one tile in `vector_composite_at`'s shape culling.
const VECTOR_TILE: usize = 16;

/// Fill the RGBA8 rows of one texel rectangle of a square image:
/// `pixel(index)` gives the RGB of full-image texel `index = y * res + x` and
/// every alpha byte is 255. `out` holds the rectangle rows at `width`.
/// Native builds run row bands on scoped threads when the rectangle is big
/// enough to pay for them; wasm stays single-threaded.
fn fill_rgba_rect<F>(out: &mut [u8], res: usize, rect: (usize, usize, usize, usize), pixel: F)
where
    F: Fn(usize) -> [u8; 3] + Sync,
{
    let (x0, y0, width, height) = rect;
    let write = |band: &mut [u8], first_row: usize| {
        for (row, line) in band.chunks_mut(width * 4).enumerate() {
            let base = (y0 + first_row + row) * res + x0;
            for (x, texel) in line.chunks_mut(4).enumerate() {
                let rgb = pixel(base + x);
                texel.copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
        }
    };
    #[cfg(not(target_arch = "wasm32"))]
    {
        let bands = std::thread::available_parallelism()
            .map_or(1, |count| count.get())
            .clamp(1, 16)
            .min(height.max(1));
        if bands > 1 && width * height >= 16_384 {
            let rows_per = height.div_ceil(bands);
            let write = &write;
            std::thread::scope(|scope| {
                let mut rest = out;
                let mut first_row = 0;
                while first_row < height {
                    let rows = rows_per.min(height - first_row);
                    let (band, tail) = rest.split_at_mut(rows * width * 4);
                    rest = tail;
                    scope.spawn(move || write(band, first_row));
                    first_row += rows;
                }
            });
            return;
        }
    }
    write(out, 0);
}

/// `bleed_padding` for one rectangle of a square image. Texels outside the
/// rectangle are unknown neighbours; callers expand the rectangle by the pass
/// count so the inner part matches a full-image bleed. Like `bleed_padding`,
/// it only visits the frontier of uncovered texels beside known texels.
#[allow(clippy::too_many_arguments)]
fn bleed_padding_region(
    pixels: &mut [u8],
    coverage: &[u8],
    res: usize,
    x0: usize,
    y0: usize,
    width: usize,
    height: usize,
    passes: usize,
) {
    let texels = width * height;
    if texels == 0 {
        return;
    }
    let mut known: Vec<bool> = Vec::with_capacity(texels);
    for row in 0..height {
        let base = (y0 + row) * res + x0;
        known.extend(coverage[base..base + width].iter().map(|value| *value != 0));
    }
    let known_count = known.iter().filter(|value| **value).count();
    let mut queued = vec![false; texels];
    let mut frontier: Vec<usize> = Vec::new();
    let scan_known = known_count <= texels - known_count;
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            if known[index] != scan_known {
                continue;
            }
            let lx0 = x.saturating_sub(1);
            let lx1 = (x + 1).min(width - 1);
            let ly0 = y.saturating_sub(1);
            let ly1 = (y + 1).min(height - 1);
            for ny in ly0..=ly1 {
                let row = ny * width;
                for nx in lx0..=lx1 {
                    let neighbor = row + nx;
                    if known[neighbor] == scan_known {
                        continue;
                    }
                    let target = if scan_known { neighbor } else { index };
                    if !queued[target] {
                        queued[target] = true;
                        frontier.push(target);
                    }
                }
            }
        }
    }
    let mut updates: Vec<(usize, [u8; 3])> = Vec::new();
    let mut next: Vec<usize> = Vec::new();
    for _ in 0..passes {
        if frontier.is_empty() {
            break;
        }
        updates.clear();
        for &index in &frontier {
            queued[index] = false;
            let x = index % width;
            let y = index / width;
            let mut sum = [0u32; 3];
            let mut count = 0u32;
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                        continue;
                    }
                    let neighbor = ny as usize * width + nx as usize;
                    if !known[neighbor] {
                        continue;
                    }
                    let at = neighbor * 4;
                    sum[0] += pixels[at] as u32;
                    sum[1] += pixels[at + 1] as u32;
                    sum[2] += pixels[at + 2] as u32;
                    count += 1;
                }
            }
            if let (Some(r), Some(g), Some(b)) = (
                sum[0].checked_div(count),
                sum[1].checked_div(count),
                sum[2].checked_div(count),
            ) {
                updates.push((index, [r as u8, g as u8, b as u8]));
            }
        }
        next.clear();
        for (index, rgb) in &updates {
            let at = index * 4;
            pixels[at] = rgb[0];
            pixels[at + 1] = rgb[1];
            pixels[at + 2] = rgb[2];
            known[*index] = true;
        }
        for &(index, _) in &updates {
            let x = index % width;
            let y = index / width;
            let lx0 = x.saturating_sub(1);
            let lx1 = (x + 1).min(width - 1);
            let ly0 = y.saturating_sub(1);
            let ly1 = (y + 1).min(height - 1);
            for ny in ly0..=ly1 {
                let row = ny * width;
                for nx in lx0..=lx1 {
                    let neighbor = row + nx;
                    if !known[neighbor] && !queued[neighbor] {
                        queued[neighbor] = true;
                        next.push(neighbor);
                    }
                }
            }
        }
        std::mem::swap(&mut frontier, &mut next);
    }
}

/// Per-tile shape lists and precomputed shape bounds of one Vector layer, so a
/// composite computes each shape's bounds once instead of per texel.
struct VectorTiles {
    tiles: Vec<Vec<u32>>,
    bounds: Vec<[f32; 4]>,
}

/// Per-channel Vector paint context for `vector_pixel`: channel, resolution,
/// background colour, opaque-layer flags, per-layer tile lists and tile grid
/// width.
struct VectorPixelContext<'a> {
    channel: Channel,
    resolution: u32,
    default_rgb: [u8; 3],
    opaque_solid_layers: [bool; LAYER_COUNT],
    tiles: &'a [VectorTiles],
    grid: usize,
}

/// Per-tile lists of shape indices of one layer that can touch a texel in the
/// tile, in paint order. `touches_pixel` accepts pixel `x` when
/// `x + 1 >= min * resolution` and `x <= max * resolution`, so the pixel range
/// grows by one on each side of the shape bounds.
fn vector_tile_shapes(
    record: Option<&VectorLayer>,
    resolution: u32,
    res: usize,
    grid: usize,
) -> VectorTiles {
    let mut tiles: Vec<Vec<u32>> = vec![Vec::new(); grid * grid];
    let Some(record) = record else {
        return VectorTiles {
            tiles,
            bounds: Vec::new(),
        };
    };
    let res_f = resolution as f32;
    let last = res.saturating_sub(1) as i64;
    let shape_bounds: Vec<[f32; 4]> = record
        .shapes
        .iter()
        .map(|shape| shape.kind.bounds())
        .collect();
    for (shape_index, shape) in record.shapes.iter().enumerate() {
        if shape.opacity <= 0.0 {
            continue;
        }
        let bounds = shape_bounds[shape_index];
        let pixel = |value: f32| (value * res_f).floor() as i64;
        let min_x = (pixel(bounds[0]).saturating_sub(1)).clamp(0, last) as usize / VECTOR_TILE;
        let max_x = (pixel(bounds[2]).saturating_add(1)).clamp(0, last) as usize / VECTOR_TILE;
        let min_y = (pixel(bounds[1]).saturating_sub(1)).clamp(0, last) as usize / VECTOR_TILE;
        let max_y = (pixel(bounds[3]).saturating_add(1)).clamp(0, last) as usize / VECTOR_TILE;
        for ty in min_y..=max_y {
            for tx in min_x..=max_x {
                tiles[ty * grid + tx].push(shape_index as u32);
            }
        }
    }
    VectorTiles {
        tiles,
        bounds: shape_bounds,
    }
}

/// True when the shape bounds `[min_u, min_v, max_u, max_v]` touch the pixel
/// around `center`, with the same test as `Shape::touches_pixel`.
#[inline]
fn pixel_touches(uv: [f32; 2], resolution: u32, bounds: [f32; 4]) -> bool {
    let half = 0.5 / resolution.max(1) as f32;
    uv[0] + half >= bounds[0]
        && uv[0] - half <= bounds[2]
        && uv[1] + half >= bounds[1]
        && uv[1] - half <= bounds[3]
}

/// 256 px PNG thumbnail of the Base channel for the .simp container preview.
///
/// Vector paint samples the image at 256 px directly (`preview_rgba`) instead
/// of compositing the full resolution and scaling it down, so an autosave
/// stays quick on a document with many Vector shapes. Pixel paint keeps its
/// full-resolution composite and nearest downsample, as before.
pub(crate) fn preview_png_256(paint: &Paint) -> Result<Vec<u8>, String> {
    const PREVIEW_SIZE: u32 = 256;
    if !paint.is_active() || paint.resolution() == 0 {
        return Err("there is no paint to preview".to_string());
    }
    let (res, rgba) = if paint.mode == PaintMode::Vector {
        let res = paint.resolution().min(PREVIEW_SIZE) as usize;
        (res, paint.preview_rgba(Channel::Base, res as u32))
    } else {
        (paint.resolution() as usize, paint.base_rgba())
    };
    let out = PREVIEW_SIZE as usize;
    let mut thumb = vec![0u8; out * out * 4];
    for y in 0..out {
        for x in 0..out {
            let sx = (x * res / out).min(res - 1);
            let sy = (y * res / out).min(res - 1);
            let from = (sy * res + sx) * 4;
            let to = (y * out + x) * 4;
            thumb[to..to + 4].copy_from_slice(&rgba[from..from + 4]);
        }
    }
    encode_png_rgba(PREVIEW_SIZE, PREVIEW_SIZE, &thumb)
}

/// Decode an RGBA8 PNG into width, height and pixels.
pub fn decode_png_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder
        .read_info()
        .map_err(|error| format!("bad PNG: {error}"))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| "PNG is too large".to_string())?;
    let mut buffer = vec![0u8; size];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|error| format!("bad PNG frame: {error}"))?;
    if info.color_type != png::ColorType::Rgba {
        return Err(format!("PNG must be RGBA, got {:?}", info.color_type));
    }
    buffer.truncate(info.buffer_size());
    Ok((info.width, info.height, buffer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::primitives;
    use serde_json::json;

    fn cube_paint(resolution: u32) -> Paint {
        Paint::unwrap(&primitives::cube(1.0), resolution).expect("unwrap")
    }

    fn covered_uv(paint: &Paint) -> [f32; 2] {
        let res = paint.resolution() as usize;
        for y in 0..res {
            for x in 0..res {
                if paint.coverage()[y * res + x] != 0 {
                    return [(x as f32 + 0.5) / res as f32, (y as f32 + 0.5) / res as f32];
                }
            }
        }
        panic!("no covered texel");
    }

    fn options(channel: Channel) -> PaintStrokeOptions {
        PaintStrokeOptions {
            channel,
            layer: 0,
            color: [220, 40, 30],
            value: 1.0,
            radius: 0.08,
            hardness: 0.5,
            flow: 1.0,
            opacity: 1.0,
            erase: false,
            invert: false,
        }
    }

    /// A Vector paint whose one quad face covers the whole UV atlas.
    fn vector_paint(resolution: u32) -> Paint {
        let uv = UvLayout {
            faces: vec![vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]],
            corner_verts: Vec::new(),
        };
        let coverage = rasterize_coverage_from_uv(&uv, resolution).expect("full UV coverage");
        Paint {
            mode: PaintMode::Vector,
            resolution,
            uv: shared_uv(uv),
            channels: std::array::from_fn(|_| ChannelStack::new()),
            vector: VectorPaint::new(),
            coverage: coverage_mask(coverage),
            coverage_cache: Arc::new(CoverageCache::default()),
        }
    }

    fn add_vector_shape(
        paint: &mut Paint,
        channel: Channel,
        layer: usize,
        shape: serde_json::Value,
    ) -> u32 {
        let input = ShapeInput::from_json(&shape, channel).expect("valid vector shape");
        paint
            .vector_mut()
            .expect("vector paint")
            .add_shapes(channel, layer, &[input])
            .expect("add vector shape")[0]
    }

    fn cover_rect(fill: serde_json::Value) -> serde_json::Value {
        json!({
            "kind": "rect",
            "center": [0.5, 0.5],
            "half_size": [0.5, 0.5],
            "rotation": 0.0,
            "fill": fill,
            "opacity": 1.0
        })
    }

    fn cube_with_extras(extras: Vec<(Mesh, Vec3)>) -> Mesh {
        let base = primitives::cube(1.0);
        let mut polys = base.to_polys();
        for (extra, offset) in extras {
            let first = polys.positions.len() as u32;
            for position in extra.positions() {
                polys.positions.push(position + offset);
            }
            for index in 0..extra.face_count() {
                let face = FaceId::new(index as u32);
                let corners = extra
                    .face_verts(face)
                    .iter()
                    .map(|vert| vert.raw() + first)
                    .collect();
                polys.faces.push(corners);
            }
        }
        Mesh::from_polygons(polys.positions, polys.faces).expect("combined mesh")
    }

    fn cube_with_extra(extra: Mesh, offset: Vec3) -> Mesh {
        cube_with_extras(vec![(extra, offset)])
    }

    fn face_texels(uvs: &[[f32; 2]], res: usize) -> Vec<usize> {
        let layout = UvLayout {
            faces: vec![uvs.to_vec()],
            corner_verts: Vec::new(),
        };
        let coverage = rasterize_coverage_from_uv(&layout, res as u32).expect("face coverage");
        coverage
            .iter()
            .enumerate()
            .filter_map(|(index, value)| (*value != 0).then_some(index))
            .collect()
    }

    fn centroid_uv(uvs: &[[f32; 2]]) -> [f32; 2] {
        let mut sum = [0.0f32; 2];
        for uv in uvs {
            sum[0] += uv[0];
            sum[1] += uv[1];
        }
        [sum[0] / uvs.len() as f32, sum[1] / uvs.len() as f32]
    }

    #[test]
    fn append_faces_allocates_free_cells_and_preserves_old_paint_and_layers() {
        use std::collections::HashSet;

        let old_mesh = primitives::cube(1.0);
        let resolution = 512u32;
        let res = resolution as usize;
        let old_faces = old_mesh.face_count();
        let mut paint = Paint::unwrap(&old_mesh, resolution).expect("unwrap");
        paint
            .fill(&PaintFillOptions {
                channel: Channel::Base,
                layer: 0,
                color: [200, 40, 30],
                value: 1.0,
                erase: false,
                invert: false,
                uv: None,
            })
            .expect("fill old base layer");
        paint
            .set_layer(
                Channel::Base,
                1,
                Some("Detail"),
                Some(BlendMode::Multiply),
                Some(0.6),
            )
            .expect("old layer settings");
        let old_paint = paint.clone();
        let old_coverage = paint.coverage().to_vec();
        let old_composite = paint.composite(Channel::Base);
        let old_face_texels: Vec<Vec<usize>> = old_paint
            .uv()
            .faces
            .iter()
            .map(|uvs| face_texels(uvs, res))
            .collect();

        let combined = cube_with_extra(primitives::cone(0.3, 0.8, 6), Vec3::new(2.0, 0.0, 0.0));
        assert!(combined.face_count() > old_faces, "extra shape was added");
        paint
            .append_faces(&combined, old_faces)
            .expect("append new faces");
        assert!(paint.validate(&combined).is_ok());
        assert_eq!(
            &paint.uv().faces[..old_faces],
            &old_paint.uv().faces[..],
            "old face UVs stay byte-identical"
        );
        assert_eq!(
            &paint.uv().corner_verts[..old_faces],
            &old_paint.uv().corner_verts[..],
            "old face corner vertices stay"
        );
        for channel in Channel::ALL {
            for layer in 0..LAYER_COUNT {
                assert_eq!(
                    paint.layer(channel, layer),
                    old_paint.layer(channel, layer),
                    "old {channel:?} layer {layer} pixels and settings stay"
                );
            }
        }
        for (texel, old) in old_coverage.iter().enumerate() {
            if *old != 0 {
                assert_ne!(
                    paint.coverage()[texel],
                    0,
                    "old covered texel {texel} stays covered"
                );
            }
        }

        let preview = paint.preview_rgba(Channel::Base, resolution);
        let default = channel_default_rgb(Channel::Base);
        let mut used = HashSet::new();
        for index in old_faces..combined.face_count() {
            let uvs = &paint.uv().faces[index];
            assert_eq!(
                uvs.len(),
                combined.face_verts(FaceId::new(index as u32)).len()
            );
            for uv in uvs {
                assert!(uv[0].is_finite() && uv[1].is_finite());
                assert!((0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1]));
            }
            let texels = face_texels(uvs, res);
            assert!(!texels.is_empty(), "new face {index} covers a texel");
            for texel in texels {
                assert_eq!(
                    old_coverage[texel], 0,
                    "new face {index} does not reuse old painted texels"
                );
                assert_ne!(
                    paint.coverage()[texel],
                    0,
                    "new face {index} texel {texel} is covered"
                );
                assert!(
                    used.insert(texel),
                    "new face {index} shares atlas texel {texel} with another new face"
                );
                let at = texel * 4;
                assert_eq!(
                    &preview[at..at + 4],
                    &[default[0], default[1], default[2], 255],
                    "new face {index} samples the untouched layer default, not old paint"
                );
            }
            assert_eq!(
                paint
                    .point_at_uv(&combined, centroid_uv(uvs))
                    .map(|(face, _)| face.index()),
                Some(index),
                "new face {index} owns its chart at its UV centroid"
            );
        }
        for (index, (old_uv, old_texels)) in old_paint
            .uv()
            .faces
            .iter()
            .zip(&old_face_texels)
            .enumerate()
        {
            assert_eq!(
                paint
                    .point_at_uv(&combined, centroid_uv(old_uv))
                    .map(|(face, _)| face.index()),
                Some(index),
                "old face {index} keeps its painted chart"
            );
            for texel in old_texels {
                let at = texel * 4;
                assert_eq!(
                    &preview[at..at + 4],
                    &[200, 40, 30, 255],
                    "old face {index} still samples its paint"
                );
            }
        }
        let composite = paint.composite(Channel::Base);
        for (texel, old) in old_coverage.iter().enumerate() {
            if *old != 0 {
                let at = texel * 4;
                assert_eq!(
                    &composite[at..at + 4],
                    &old_composite[at..at + 4],
                    "old covered composite texel {texel} stays identical"
                );
            }
        }
    }

    #[test]
    fn append_faces_packs_tight_64_px_atlas_and_keeps_each_cell_separate() {
        use std::collections::HashSet;

        let old_mesh = primitives::cube(1.0);
        let mut paint = cube_paint(64);
        let old_faces = old_mesh.face_count();
        let old_uv = paint.uv().clone();
        let old_coverage = paint.coverage().to_vec();
        let extra = primitives::plane(1.0, 13);
        let new_faces = extra.face_count();
        let combined = cube_with_extra(extra, Vec3::new(2.0, 0.0, 0.0));
        assert_eq!(combined.face_count() - old_faces, new_faces);
        paint
            .append_faces(&combined, old_faces)
            .unwrap_or_else(|error| panic!("pack {new_faces} new faces at 64 px: {error}"));
        assert!(paint.validate(&combined).is_ok());
        assert_eq!(paint.uv().faces[..old_faces], old_uv.faces[..]);
        for (texel, old) in old_coverage.iter().enumerate() {
            if *old != 0 {
                assert_ne!(paint.coverage()[texel], 0);
            }
        }
        let mut used = HashSet::new();
        for index in old_faces..combined.face_count() {
            let texels = face_texels(&paint.uv().faces[index], 64);
            assert!(
                !texels.is_empty(),
                "new face {index} has at least one texel"
            );
            for texel in texels {
                assert_eq!(
                    old_coverage[texel], 0,
                    "new face {index} stays off old atlas texels"
                );
                assert!(
                    used.insert(texel),
                    "new face {index} shares atlas texel {texel}"
                );
            }
        }
    }

    #[test]
    fn append_faces_uses_one_pixel_cells_for_triangles_and_n_gons_in_a_full_64_px_atlas() {
        use std::collections::HashSet;

        let old_mesh = primitives::cube(1.0);
        let mut paint = cube_paint(64);
        let old_faces = old_mesh.face_count();
        let old_coverage = paint.coverage().to_vec();
        let combined = cube_with_extras(vec![
            (primitives::plane(1.0, 17), Vec3::new(2.0, 0.0, 0.0)),
            (primitives::cone(0.3, 0.8, 6), Vec3::new(4.0, 0.0, 0.0)),
        ]);
        let new_faces = combined.face_count() - old_faces;
        assert!(
            new_faces > 239,
            "{new_faces} new faces exceed the 2 px cell capacity at 64 px"
        );
        assert!(
            (old_faces..combined.face_count())
                .any(|index| combined.face_verts(FaceId::new(index as u32)).len() >= 6),
            "the added cone base is an n-gon"
        );
        paint
            .append_faces(&combined, old_faces)
            .expect("pack one-texel cells at 64 px");
        assert!(paint.validate(&combined).is_ok());
        let mut used = HashSet::new();
        for index in old_faces..combined.face_count() {
            let texels = face_texels(&paint.uv().faces[index], 64);
            assert_eq!(
                texels.len(),
                1,
                "new face {index} with {} corners gets a 1x1 px cell",
                paint.uv().faces[index].len()
            );
            assert_eq!(
                old_coverage[texels[0]], 0,
                "new face {index} stays off old atlas texels"
            );
            assert!(
                used.insert(texels[0]),
                "new face {index} shares atlas texel {}",
                texels[0]
            );
        }
    }

    #[test]
    fn append_faces_refuses_an_atlas_with_no_free_texels_and_stays_unchanged() {
        let old_mesh = primitives::cube(1.0);
        let mut paint = cube_paint(64);
        let before_uv = paint.uv().clone();
        let before_layers = paint.clone();
        paint.coverage = coverage_mask(vec![1; 64 * 64]);
        let blocked = paint.clone();
        let combined = cube_with_extra(primitives::plane(1.0, 1), Vec3::new(2.0, 0.0, 0.0));
        let error = paint
            .append_faces(&combined, old_mesh.face_count())
            .expect_err("a full atlas has no room for new faces");
        assert!(error.contains("no free texels"), "{error}");
        assert_eq!(paint, blocked, "the failed append changes nothing");
        assert_eq!(paint.uv(), &before_uv);
        for channel in Channel::ALL {
            for layer in 0..LAYER_COUNT {
                assert_eq!(
                    paint.layer(channel, layer),
                    before_layers.layer(channel, layer)
                );
            }
        }
    }

    #[test]
    fn clones_share_the_uv_layout_and_coverage_version_tracks_changes() {
        let mesh = primitives::cube(1.0);
        let paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        let mut clone = paint.clone();
        assert!(paint.shares_uv(&clone), "clones share one UV layout");
        assert_eq!(paint.coverage_version(), clone.coverage_version());
        assert_eq!(paint, clone, "clones stay equal");
        assert!(
            paint.snapshot_matches(&clone),
            "clones match as sync snapshots"
        );

        // Paint-only edits keep the shared layout and the same coverage mask.
        clone
            .stroke(
                &options(Channel::Base),
                &[PaintDab {
                    uv: covered_uv(&paint),
                    pressure: 1.0,
                }],
            )
            .expect("stroke");
        assert!(paint.shares_uv(&clone));
        assert_eq!(paint.coverage_version(), clone.coverage_version());
        assert_ne!(paint, clone);
        assert_eq!(paint.uv_version(), clone.uv_version());
        assert!(
            !paint.snapshot_matches(&clone),
            "a stroke changes the sync snapshot"
        );

        // Adding faces builds a new UV layout and a new coverage mask.
        let old_faces = mesh.face_count();
        let old_version = paint.coverage_version();
        let old_uv_version = paint.uv_version();
        let combined = cube_with_extra(primitives::plane(1.0, 1), Vec3::new(2.0, 0.0, 0.0));
        let mut grown = paint.clone();
        grown
            .append_faces(&combined, old_faces)
            .expect("append faces");
        assert!(!paint.shares_uv(&grown), "a new layout is a new allocation");
        assert_ne!(grown.uv_version(), old_uv_version);
        assert_ne!(grown.coverage_version(), old_version);
        assert!(!paint.snapshot_matches(&grown));

        // A separately rebuilt paint with the same data compares equal, even
        // with its own layout allocation and coverage version.
        let meta = paint.to_meta();
        let other = Paint::from_meta(&meta, &HashMap::new()).expect("from_meta");
        assert!(!paint.shares_uv(&other));
        assert!(!paint.shares_layout(&other));
        assert_ne!(paint.coverage_version(), other.coverage_version());
        assert_eq!(paint, other, "equality still compares the layout contents");
        assert!(
            !paint.snapshot_matches(&other),
            "new allocations count as changed for sync"
        );

        // Shared UV layout copies before a bind changes it, and a new layout
        // misses the shared coverage cache.
        let old_verts = paint.uv().corner_verts.clone();
        let mut bound = paint.clone();
        bound.bind_mesh(&combined);
        assert!(!paint.shares_uv(&bound));
        assert_eq!(
            paint.uv().corner_verts,
            old_verts,
            "the sibling stays unchanged"
        );
        let old_samples = paint.chart_samples().expect("old samples");
        let grown_samples = grown.chart_samples().expect("grown samples");
        assert!(!Arc::ptr_eq(&old_samples, &grown_samples));
        let new_texel = paint
            .coverage()
            .iter()
            .zip(grown.coverage())
            .position(|(old, new)| *old == 0 && *new != 0)
            .expect("the appended face covers a new texel");
        assert_ne!(
            grown_samples[new_texel], 0,
            "the grown paint samples its new face instead of the old cache"
        );

        // A smaller Vector preview shares the UV layout and gets its own
        // coverage mask; a same-size preview shares both.
        let vector = vector_paint(128);
        let preview = vector.vector_preview_at(64).expect("preview");
        assert!(vector.shares_uv(&preview));
        assert!(!vector.shares_layout(&preview));
        assert_ne!(vector.coverage_version(), preview.coverage_version());
        let same_size = vector.vector_preview_at(128).expect("same-size preview");
        assert!(vector.shares_uv(&same_size));
        assert!(vector.shares_layout(&same_size));
        assert_eq!(vector.coverage_version(), same_size.coverage_version());
        assert!(Arc::ptr_eq(&vector.coverage, &same_size.coverage));
    }

    #[test]
    fn texel_rgb_matches_composite_for_pixel_and_vector_paint() {
        // Pixel paint: a filled layer over the cube. Covered texels match the
        // composite; uncovered texels read the background (the composite's
        // bled island padding is not part of a pick).
        let mut pixel = cube_paint(64);
        let fill = PaintFillOptions {
            channel: Channel::Base,
            layer: 0,
            color: [220, 40, 30],
            value: 1.0,
            erase: false,
            invert: false,
            uv: None,
        };
        pixel.fill(&fill).expect("fill base layer");
        let composite = pixel.composite(Channel::Base);
        for y in 0..64usize {
            for x in 0..64usize {
                let uv = [(x as f32 + 0.5) / 64.0, (y as f32 + 0.5) / 64.0];
                let at = (y * 64 + x) * 4;
                let picked = pixel.texel_rgb(Channel::Base, uv).expect("pixel pick");
                if pixel.coverage()[y * 64 + x] != 0 {
                    assert_eq!(
                        picked,
                        [composite[at], composite[at + 1], composite[at + 2]],
                        "pixel texel {x},{y}"
                    );
                } else {
                    assert_eq!(picked, [206, 215, 229], "padding texel {x},{y}");
                }
            }
        }

        // Vector paint: one rotated ellipse in the Emissive layer, so both
        // the coverage test and the 4x4 sample masks are exercised.
        let mut vector = vector_paint(64);
        add_vector_shape(
            &mut vector,
            Channel::Emissive,
            1,
            json!({
                "kind": "ellipse",
                "center": [0.4, 0.6],
                "radii": [0.3, 0.2],
                "rotation": 0.4,
                "fill": {"type": "solid", "color": "#3060ff"},
                "opacity": 0.75
            }),
        );
        let composite = vector.composite(Channel::Emissive);
        for y in 0..64usize {
            for x in 0..64usize {
                let uv = [(x as f32 + 0.5) / 64.0, (y as f32 + 0.5) / 64.0];
                let at = (y * 64 + x) * 4;
                let picked = vector
                    .texel_rgb(Channel::Emissive, uv)
                    .expect("vector pick");
                assert_eq!(
                    picked,
                    [composite[at], composite[at + 1], composite[at + 2]],
                    "vector texel {x},{y}"
                );
            }
        }
        assert_eq!(
            vector.texel_rgb(Channel::Emissive, [1.5, -0.2]),
            vector.texel_rgb(Channel::Emissive, [0.999, 0.0001])
        );
        // A channel with no shapes reads the background, like the composite.
        assert_eq!(
            vector.texel_rgb(Channel::Base, [0.5, 0.5]),
            Some([206, 215, 229])
        );
        assert_eq!(
            Paint::default().texel_rgb(Channel::Base, [0.5, 0.5]),
            Some([206, 215, 229])
        );
    }

    #[test]
    fn preview_rgba_samples_the_active_channel_at_a_smaller_side() {
        let mut paint = cube_paint(128);
        let fill = PaintFillOptions {
            channel: Channel::Base,
            layer: 0,
            color: [220, 40, 30],
            value: 1.0,
            erase: false,
            invert: false,
            uv: None,
        };
        paint.fill(&fill).expect("fill base layer");
        let preview = paint.preview_rgba(Channel::Base, 32);
        assert_eq!(preview.len(), 32 * 32 * 4);
        let pixels: Vec<[u8; 4]> = preview.as_chunks::<4>().0.to_vec();
        assert!(
            pixels.contains(&[220, 40, 30, 255]),
            "covered preview texels show the filled colour"
        );
        assert!(
            pixels.contains(&[206, 215, 229, 255]),
            "empty preview texels show the base background"
        );
        assert_eq!(paint.preview_rgba(Channel::Height, 64).len(), 64 * 64 * 4);
        assert!(Paint::default().preview_rgba(Channel::Base, 32).is_empty());
    }

    #[test]
    fn preview_rgba_matches_composite_blending_on_covered_texels() {
        let check = |paint: &Paint, channel: Channel| {
            let res = paint.resolution() as usize;
            let composite = paint.composite(channel);
            let preview = paint.preview_rgba(channel, res as u32);
            for texel in 0..res * res {
                if paint.coverage()[texel] == 0 {
                    continue;
                }
                let at = texel * 4;
                assert_eq!(
                    &preview[at..at + 4],
                    &composite[at..at + 4],
                    "preview disagrees with composite for {channel:?} at texel {texel}"
                );
            }
        };
        let mut paint = cube_paint(64);
        let uv = covered_uv(&paint);
        let mut fill = PaintFillOptions {
            channel: Channel::Base,
            layer: 0,
            color: [200, 60, 40],
            value: 1.0,
            erase: false,
            invert: false,
            uv: Some(uv),
        };
        paint.fill(&fill).expect("base fill");
        fill.layer = 1;
        fill.color = [80, 140, 220];
        paint.fill(&fill).expect("second layer fill");
        paint
            .set_layer(Channel::Base, 0, None, Some(BlendMode::Multiply), Some(0.8))
            .expect("lower blend mode");
        for (mode, opacity) in [
            (BlendMode::Normal, 0.5),
            (BlendMode::Multiply, 0.75),
            (BlendMode::Add, 0.5),
            (BlendMode::Overlay, 0.6),
            (BlendMode::Erase, 0.4),
        ] {
            paint
                .set_layer(Channel::Base, 1, None, Some(mode), Some(opacity))
                .expect("blend mode");
            check(&paint, Channel::Base);
        }

        let mut height = cube_paint(64);
        fill.channel = Channel::Height;
        fill.layer = 0;
        fill.value = 0.8;
        height.fill(&fill).expect("height fill");
        fill.layer = 1;
        fill.value = 0.25;
        height.fill(&fill).expect("second height layer fill");
        height
            .set_layer(Channel::Height, 0, None, Some(BlendMode::Add), Some(0.7))
            .expect("height lower blend mode");
        for (mode, opacity) in [
            (BlendMode::Normal, 0.5),
            (BlendMode::Multiply, 0.75),
            (BlendMode::Add, 0.5),
            (BlendMode::Overlay, 0.6),
            (BlendMode::Erase, 0.4),
        ] {
            height
                .set_layer(Channel::Height, 1, None, Some(mode), Some(opacity))
                .expect("height blend mode");
            check(&height, Channel::Height);
        }

        for channel in [
            Channel::Roughness,
            Channel::Metalness,
            Channel::Occlusion,
            Channel::Emissive,
        ] {
            let mut other = cube_paint(64);
            fill.channel = channel;
            fill.layer = 0;
            fill.color = [230, 70, 30];
            fill.value = 0.65;
            other.fill(&fill).expect("scalar or emissive fill");
            fill.layer = 1;
            fill.color = [40, 180, 220];
            fill.value = 0.3;
            other.fill(&fill).expect("second layer fill");
            other
                .set_layer(channel, 0, None, Some(BlendMode::Overlay), Some(0.7))
                .expect("lower blend mode");
            for (mode, opacity) in [
                (BlendMode::Normal, 0.5),
                (BlendMode::Multiply, 0.75),
                (BlendMode::Add, 0.5),
                (BlendMode::Overlay, 0.6),
                (BlendMode::Erase, 0.4),
            ] {
                other
                    .set_layer(channel, 1, None, Some(mode), Some(opacity))
                    .expect("blend mode");
                check(&other, channel);
            }
        }
    }

    #[test]
    fn box_unwrap_covers_every_face_inside_the_atlas() {
        let mesh = primitives::cube(1.0);
        let faces = unwrap_box(&mesh, 128).expect("box unwrap");
        assert_eq!(faces.len(), mesh.face_count());
        for (index, uvs) in faces.iter().enumerate() {
            let degree = mesh.face_degree(FaceId::new(index as u32));
            assert_eq!(uvs.len(), degree);
            for uv in uvs {
                assert!(uv[0].is_finite() && uv[1].is_finite());
                assert!((0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1]));
            }
        }
        let mut layout = UvLayout {
            faces,
            corner_verts: Vec::new(),
        };
        layout.bind_mesh(&mesh);
        let coverage = rasterize_coverage_from_uv(&layout, 128).expect("coverage");
        let covered = coverage.iter().filter(|texel| **texel != 0).count();
        assert!(
            covered > 128 * 128 / 2,
            "box unwrap covers {covered} texels"
        );
        let paint = Paint {
            mode: PaintMode::Pixel,
            resolution: 128,
            uv: shared_uv(layout),
            channels: std::array::from_fn(|_| ChannelStack::new()),
            vector: VectorPaint::new(),
            coverage: coverage_mask(coverage),
            coverage_cache: Arc::new(CoverageCache::default()),
        };
        paint.validate(&mesh).expect("box UVs are valid");
        for index in 0..mesh.face_count() {
            let face = FaceId::new(index as u32);
            let point = mesh.face_centroid(face);
            let uv = paint.uv_at_point(&mesh, face, point).expect("a box UV");
            assert_eq!(paint.point_at_uv(&mesh, uv).expect("a point").0, face);
        }
    }

    #[test]
    fn unwrap_covers_every_face_corner_and_texel() {
        let mesh = primitives::cube(1.0);
        let paint = Paint::unwrap(&mesh, 128).expect("unwrap");
        assert_eq!(paint.resolution(), 128);
        assert_eq!(paint.uv().faces.len(), mesh.face_count());
        for (face, uvs) in paint.uv().faces.iter().enumerate() {
            assert_eq!(uvs.len(), mesh.face_degree(FaceId::new(face as u32)));
            for uv in uvs {
                assert!(uv[0].is_finite() && uv[1].is_finite());
                assert!((0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1]));
            }
        }
        assert!(paint.coverage().iter().any(|value| *value != 0));
        assert!(paint.validate(&mesh).is_ok());
        assert_eq!(paint.painted_texels(Channel::Base, 0), 0);
    }

    #[test]
    fn unwrap_refuses_an_empty_mesh_and_bad_resolution() {
        assert!(Paint::unwrap(&Mesh::default(), 128).is_err());
        let mesh = primitives::cube(1.0);
        assert!(Paint::unwrap(&mesh, 16).is_err());
        assert!(Paint::unwrap(&mesh, 4096).is_err());
    }

    #[test]
    fn uv_point_mapping_round_trips_and_rejects_gaps() {
        let mesh = primitives::cube(1.0);
        let paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        assert_eq!(
            paint.uv_triangles().len(),
            mesh.face_count() * 2,
            "each cube face gives two UV triangles"
        );
        for index in 0..mesh.face_count() {
            let face = FaceId::new(index as u32);
            let point = mesh.face_centroid(face);
            let uv = paint
                .uv_at_point(&mesh, face, point)
                .expect("a UV at the face centre");
            let (mapped_face, mapped_point) =
                paint.point_at_uv(&mesh, uv).expect("a point at the UV");
            assert_eq!(mapped_face, face);
            assert!(
                mapped_point.distance(point) < 1e-4,
                "face {index} maps back to {mapped_point:?}, expected {point:?}"
            );
            let corners = mesh.face_positions(face);
            for (corner_uv, expected) in paint.uv().faces[index].iter().zip(corners) {
                let (corner_face, corner_point) = paint
                    .point_at_uv(&mesh, *corner_uv)
                    .expect("a point at a face corner UV");
                assert_eq!(corner_face, face);
                assert!(
                    corner_point.distance(expected) < 1e-3,
                    "face {index} corner maps back to {corner_point:?}, expected {expected:?}"
                );
            }
        }
        let cylinder = primitives::cylinder(0.4, 1.0, 16);
        let cylinder_paint = Paint::unwrap(&cylinder, 128).expect("cylinder unwrap");
        let expected_triangles: usize = (0..cylinder.face_count())
            .map(|index| {
                let degree = cylinder.face_degree(FaceId::new(index as u32));
                if degree == 4 { 2 } else { degree - 2 }
            })
            .sum();
        assert_eq!(
            cylinder_paint.uv_triangles().len(),
            expected_triangles,
            "cylinder quads and n-gon caps triangulate"
        );
        for index in 0..cylinder.face_count() {
            let face = FaceId::new(index as u32);
            let point = cylinder.face_centroid(face);
            let uv = cylinder_paint
                .uv_at_point(&cylinder, face, point)
                .expect("a cylinder UV");
            let (mapped_face, mapped_point) = cylinder_paint
                .point_at_uv(&cylinder, uv)
                .expect("a cylinder point");
            assert_eq!(mapped_face, face);
            assert!(
                mapped_point.distance(point) < 1e-4,
                "cylinder face {index} maps back to {mapped_point:?}, expected {point:?}"
            );
        }
        let res = paint.resolution() as usize;
        let gap = (0..res * res)
            .find(|index| paint.coverage()[*index] == 0)
            .expect("an uncovered texel");
        let gap_uv = [
            ((gap % res) as f32 + 0.5) / res as f32,
            ((gap / res) as f32 + 0.5) / res as f32,
        ];
        assert!(
            paint.point_at_uv(&mesh, gap_uv).is_none(),
            "uncovered UV space has no model point"
        );
        assert!(paint.point_at_uv(&mesh, [1.1, 0.5]).is_none());
        assert!(paint.point_at_uv(&mesh, [f32::NAN, 0.5]).is_none());
    }

    #[test]
    fn brush_paints_base_colour_and_erases_it() {
        let mut paint = cube_paint(128);
        let uv = covered_uv(&paint);
        let before = paint.painted_texels(Channel::Base, 0);
        let mut opts = options(Channel::Base);
        opts.radius = 0.12;
        let changed = paint
            .stroke(&opts, &[PaintDab { uv, pressure: 1.0 }])
            .expect("stroke");
        assert!(changed > 0);
        assert!(paint.painted_texels(Channel::Base, 0) > before);
        let base = paint.base_rgba();
        let res = paint.resolution() as usize;
        let x = (uv[0] * res as f32).floor() as usize;
        let y = (uv[1] * res as f32).floor() as usize;
        let at = (y * res + x) * 4;
        assert_eq!(&base[at..at + 3], &[220, 40, 30]);

        let mut erase = opts;
        erase.erase = true;
        let changed = paint
            .stroke(&erase, &[PaintDab { uv, pressure: 1.0 }])
            .expect("erase");
        assert!(changed > 0);
        let base = paint.base_rgba();
        let at = (y * res + x) * 4;
        assert_ne!(&base[at..at + 3], &[220, 40, 30]);
    }

    #[test]
    fn zero_pressure_and_outside_dabs_do_not_allocate_pixels() {
        let mut paint = cube_paint(128);
        let uv = covered_uv(&paint);
        let opts = options(Channel::Base);
        let changed = paint
            .stroke(&opts, &[PaintDab { uv, pressure: 0.0 }])
            .expect("zero pressure");
        assert_eq!(changed, 0);
        assert!(paint.layer(Channel::Base, 0).expect("layer").is_empty());
        let changed = paint
            .stroke(
                &opts,
                &[PaintDab {
                    uv: [-0.5, -0.5],
                    pressure: 1.0,
                }],
            )
            .expect("outside");
        assert_eq!(changed, 0);
        assert!(paint.layer(Channel::Base, 0).expect("layer").is_empty());
    }

    #[test]
    fn scalar_channels_paint_values_and_height_invert_paints_down() {
        let mut paint = cube_paint(128);
        let uv = covered_uv(&paint);
        let mut opts = options(Channel::Height);
        opts.value = 1.0;
        opts.radius = 0.12;
        paint
            .stroke(&opts, &[PaintDab { uv, pressure: 1.0 }])
            .expect("height up");
        let res = paint.resolution() as usize;
        let x = (uv[0] * res as f32).floor() as usize;
        let y = (uv[1] * res as f32).floor() as usize;
        let at = (y * res + x) * 4;
        let height = paint.composite(Channel::Height);
        assert!(height[at] > 200, "height up: {}", height[at]);

        let mut down = opts;
        down.invert = true;
        down.layer = 1;
        paint
            .stroke(&down, &[PaintDab { uv, pressure: 1.0 }])
            .expect("height down");
        let height = paint.composite(Channel::Height);
        assert!(height[at] < 60, "height down: {}", height[at]);

        let mut rough = options(Channel::Roughness);
        rough.value = 0.8;
        rough.invert = true;
        rough.layer = 2;
        rough.radius = 0.12;
        paint
            .stroke(&rough, &[PaintDab { uv, pressure: 1.0 }])
            .expect("roughness");
        let roughness = paint.composite(Channel::Roughness);
        assert!(
            roughness[at] > 180,
            "roughness ignores invert: {}",
            roughness[at]
        );
    }

    #[test]
    fn uv_layout_requires_matching_corner_vertex_ids() {
        let mesh = primitives::cube(1.0);
        let mut paint = cube_paint(64);
        assert!(paint.uv().matches_mesh(&mesh));
        let mut missing = paint.uv().clone();
        missing.corner_verts.clear();
        assert!(!missing.matches_mesh(&mesh));
        let mut wrong = paint.uv().clone();
        wrong.corner_verts[0][0] = 999;
        assert!(!wrong.matches_mesh(&mesh));
        paint.uv_mut_for_test().corner_verts[0][0] = 999;
        assert!(paint.validate(&mesh).is_err());
    }

    #[test]
    fn fill_floods_one_island_or_the_whole_layer() {
        let mesh = primitives::cube(1.0);
        let mut paint = Paint::unwrap(&mesh, 128).expect("unwrap");
        let uv = covered_uv(&paint);
        let opts = PaintFillOptions {
            channel: Channel::Base,
            layer: 0,
            color: [10, 200, 30],
            value: 0.5,
            erase: false,
            invert: false,
            uv: Some(uv),
        };
        let filled = paint.fill(&opts).expect("fill island");
        assert!(filled > 0);
        let all = paint.coverage().iter().filter(|v| **v != 0).count();
        assert!(filled < all, "one island is smaller than all six islands");
        assert_eq!(paint.painted_texels(Channel::Base, 0), filled);
        let base = paint.base_rgba();
        let res = paint.resolution() as usize;
        let x = (uv[0] * res as f32).floor() as usize;
        let y = (uv[1] * res as f32).floor() as usize;
        let at = (y * res + x) * 4;
        assert_eq!(&base[at..at + 3], &[10, 200, 30]);

        let mut whole = opts;
        whole.uv = None;
        whole.color = [5, 6, 7];
        let filled = paint.fill(&whole).expect("fill all");
        assert_eq!(filled, all);
        assert_eq!(paint.painted_texels(Channel::Base, 0), all);
        let mut bad = opts;
        bad.uv = Some([0.0, 0.0]);
        assert!(paint.fill(&bad).is_err());

        let mut height = PaintFillOptions {
            channel: Channel::Height,
            layer: 0,
            color: [0, 0, 0],
            value: 1.0,
            erase: false,
            invert: true,
            uv: None,
        };
        paint.fill(&height).expect("fill height down");
        let height_pixels = paint.composite(Channel::Height);
        let covered = paint
            .coverage()
            .iter()
            .position(|v| *v != 0)
            .expect("covered");
        assert!(
            height_pixels[covered * 4] < 60,
            "inverted height fill paints down"
        );
        height.invert = false;
        height.layer = 1;
        paint.fill(&height).expect("fill height up");
        let height_pixels = paint.composite(Channel::Height);
        assert!(height_pixels[covered * 4] > 200, "height fill paints up");
    }

    #[test]
    fn layers_blend_and_layer_properties_work() {
        let mut paint = cube_paint(128);
        let uv = covered_uv(&paint);
        let mut opts = options(Channel::Base);
        opts.radius = 0.15;
        opts.color = [200, 100, 50];
        paint
            .stroke(&opts, &[PaintDab { uv, pressure: 1.0 }])
            .expect("layer 0");
        opts.layer = 1;
        opts.color = [100, 100, 100];
        paint
            .stroke(&opts, &[PaintDab { uv, pressure: 1.0 }])
            .expect("layer 1");
        paint
            .set_layer(
                Channel::Base,
                1,
                Some("Grain"),
                Some(BlendMode::Multiply),
                Some(1.0),
            )
            .expect("set layer");
        assert_eq!(paint.layer(Channel::Base, 1).expect("layer").name, "Grain");
        assert_eq!(
            paint.layer(Channel::Base, 1).expect("layer").blend,
            BlendMode::Multiply
        );
        let res = paint.resolution() as usize;
        let x = (uv[0] * res as f32).floor() as usize;
        let y = (uv[1] * res as f32).floor() as usize;
        let at = (y * res + x) * 4;
        let base = paint.base_rgba();
        assert!(base[at] < 120, "multiply darkens: {}", base[at]);
        assert!(
            paint
                .set_layer(Channel::Base, 1, None, None, Some(2.0))
                .is_err()
        );
        assert!(paint.set_layer(Channel::Base, 3, None, None, None).is_err());
    }

    #[test]
    fn height_bump_bakes_a_normal_map_with_padding() {
        let mut paint = cube_paint(128);
        let uv = covered_uv(&paint);
        let flat = paint.normal_rgba();
        let res = paint.resolution() as usize;
        let x = (uv[0] * res as f32).floor() as usize;
        let y = (uv[1] * res as f32).floor() as usize;
        let at = (y * res + x) * 4;
        assert_eq!(&flat[at..at + 3], &[128, 128, 255]);

        let mut opts = options(Channel::Height);
        opts.radius = 0.12;
        opts.value = 1.0;
        paint
            .stroke(&opts, &[PaintDab { uv, pressure: 1.0 }])
            .expect("bump");
        let bump = paint.normal_rgba();
        let changed = (0..res * res)
            .filter(|index| {
                let at = index * 4;
                bump[at..at + 3] != [128, 128, 255]
            })
            .count();
        assert!(changed > 0, "the bump must tilt some normals");
        // Every covered texel has a padded neighbour with a valid normal.
        let height = paint.composite(Channel::Height);
        let covered = paint.coverage();
        let mut padded = 0;
        for y in 0..res {
            for x in 0..res {
                let index = y * res + x;
                if covered[index] != 0 {
                    continue;
                }
                let near = (x > 0 && covered[index - 1] != 0)
                    || (x + 1 < res && covered[index + 1] != 0)
                    || (y > 0 && covered[index - res] != 0)
                    || (y + 1 < res && covered[index + res] != 0);
                if near {
                    padded += 1;
                    assert_eq!(height[index * 4 + 3], 255);
                    assert_eq!(bump[index * 4 + 3], 255);
                }
            }
        }
        assert!(padded > 0, "the cube UV islands have padded edges");
    }

    #[test]
    fn normal_map_uses_opengl_green_up_and_red_right() {
        let mut paint = cube_paint(64);
        let res = paint.resolution() as usize;
        paint
            .fill(&PaintFillOptions {
                channel: Channel::Height,
                layer: 0,
                color: [0, 0, 0],
                value: 0.5,
                erase: false,
                invert: false,
                uv: None,
            })
            .expect("height base");
        let uv = covered_uv(&paint);
        let mut opts = options(Channel::Height);
        opts.radius = 0.16;
        opts.value = 1.0;
        paint
            .stroke(&opts, &[PaintDab { uv, pressure: 1.0 }])
            .expect("bump");
        let height = paint.composite(Channel::Height);
        let normal = paint.normal_rgba();
        let covered = paint.coverage();
        let mut checked_x = 0;
        let mut checked_y = 0;
        for y in 1..res - 1 {
            for x in 1..res - 1 {
                let index = y * res + x;
                if covered[index] == 0
                    || covered[index - 1] == 0
                    || covered[index + 1] == 0
                    || covered[index - res] == 0
                    || covered[index + res] == 0
                {
                    continue;
                }
                let h = |i: usize| height[i * 4] as f32 / 255.0;
                let dx = h(index + 1) - h(index - 1);
                let dy = h(index + res) - h(index - res);
                let at = index * 4;
                if dx.abs() > 0.08 {
                    checked_x += 1;
                    let red = i16::from(normal[at]) - 128;
                    assert_eq!(
                        red.signum() as f32,
                        (-dx).signum(),
                        "red must tilt left when height rises to the right at ({x},{y})"
                    );
                }
                if dy.abs() > 0.08 {
                    checked_y += 1;
                    let green = i16::from(normal[at + 1]) - 128;
                    assert_eq!(
                        green.signum() as f32,
                        dy.signum(),
                        "green must tilt up when height rises downward at ({x},{y})"
                    );
                }
            }
        }
        assert!(checked_x > 0, "the bump has left and right slopes");
        assert!(checked_y > 0, "the bump has top and bottom slopes");
    }

    #[test]
    fn mirror_copies_paint_across_the_uv_axis() {
        let mut paint = cube_paint(128);
        let res = paint.resolution() as usize;
        let mut pair = None;
        for y in 0..res {
            for x in 0..res {
                let mirror_x = res - 1 - x;
                if paint.coverage()[y * res + x] != 0
                    && paint.coverage()[y * res + mirror_x] != 0
                    && x.abs_diff(mirror_x) > 20
                {
                    pair = Some((x, y));
                    break;
                }
            }
            if pair.is_some() {
                break;
            }
        }
        let (x, y) = pair.expect("a covered texel with a covered mirror");
        let uv = [(x as f32 + 0.5) / res as f32, (y as f32 + 0.5) / res as f32];
        let mut opts = options(Channel::Base);
        opts.radius = 0.04;
        paint
            .stroke(&opts, &[PaintDab { uv, pressure: 1.0 }])
            .expect("stroke");
        let before = paint.painted_texels(Channel::Base, 0);
        let source = paint
            .layer(Channel::Base, 0)
            .expect("layer")
            .pixel(y * res + x);
        assert!(source[3] > 0, "the stroke covers its centre texel");
        let changed = paint.mirror(Channel::Base, 0, true).expect("mirror");
        assert!(changed);
        assert!(paint.painted_texels(Channel::Base, 0) > before);
        let mirrored = paint
            .layer(Channel::Base, 0)
            .expect("layer")
            .pixel(y * res + (res - 1 - x));
        assert_eq!(
            mirrored, source,
            "mirror copies the pixel across the U axis"
        );
    }

    #[test]
    fn png_round_trip_and_meta_round_trip() {
        let mut paint = cube_paint(64);
        let uv = covered_uv(&paint);
        let mut opts = options(Channel::Base);
        opts.radius = 0.2;
        paint
            .stroke(&opts, &[PaintDab { uv, pressure: 1.0 }])
            .expect("stroke");
        let meta = paint.to_meta();
        assert_eq!(meta.channels.len(), CHANNEL_COUNT);
        let textures: HashMap<String, Vec<u8>> =
            paint.layer_pngs().expect("pngs").into_iter().collect();
        let restored = Paint::from_meta(&meta, &textures).expect("restore");
        assert_eq!(restored, paint);
        let base = paint.base_rgba();
        let png = encode_png_rgba(64, 64, &base).expect("encode png");
        let (w, h, rgba) = decode_png_rgba(&png).expect("decode");
        assert_eq!((w, h), (64, 64));
        assert_eq!(rgba, base);
        assert!(Paint::default().surface_rgba().is_empty());
        assert!(Paint::default().metallic_roughness_rgba().is_empty());
    }

    #[test]
    fn occlusion_and_emissive_channels_paint_and_composite() {
        assert_eq!(CHANNEL_COUNT, 6);
        assert_eq!(
            Channel::ALL.map(Channel::name),
            [
                "base",
                "roughness",
                "metalness",
                "height",
                "occlusion",
                "emissive"
            ]
        );
        assert_eq!(Channel::from_name("ao"), Some(Channel::Occlusion));
        assert_eq!(Channel::from_name("emission"), Some(Channel::Emissive));
        assert!(Channel::Base.is_color() && Channel::Emissive.is_color());
        assert!(!Channel::Roughness.is_color() && !Channel::Occlusion.is_color());
        assert_eq!(channel_default_rgb(Channel::Base), default_base_color());
        assert_eq!(channel_default_rgb(Channel::Occlusion), [255, 255, 255]);
        assert_eq!(channel_default_rgb(Channel::Emissive), [0, 0, 0]);

        let mut paint = cube_paint(64);
        let uv = covered_uv(&paint);
        let res = paint.resolution() as usize;
        let x = (uv[0] * res as f32).floor() as usize;
        let y = (uv[1] * res as f32).floor() as usize;
        let at = (y * res + x) * 4;

        let mut occlusion = options(Channel::Occlusion);
        occlusion.value = 0.25;
        occlusion.radius = 0.12;
        occlusion.invert = true;
        assert_eq!(
            occlusion.resolved_color(),
            [64, 64, 64],
            "occlusion ignores invert"
        );
        paint
            .stroke(&occlusion, &[PaintDab { uv, pressure: 1.0 }])
            .expect("occlusion stroke");
        assert!(paint.channel_painted(Channel::Occlusion));
        assert_eq!(paint.composite(Channel::Occlusion)[at], 64);
        assert_eq!(
            paint.preview_rgba(Channel::Occlusion, 32).len(),
            32 * 32 * 4
        );

        let mut emissive = options(Channel::Emissive);
        emissive.color = [210, 90, 30];
        emissive.radius = 0.12;
        assert_eq!(emissive.resolved_color(), [210, 90, 30]);
        paint
            .stroke(&emissive, &[PaintDab { uv, pressure: 1.0 }])
            .expect("emissive stroke");
        assert!(paint.channel_painted(Channel::Emissive));
        let map = paint.composite(Channel::Emissive);
        assert_eq!(&map[at..at + 3], &[210, 90, 30]);
        let preview = paint.preview_rgba(Channel::Emissive, res as u32);
        assert_eq!(&preview[at..at + 4], &[210, 90, 30, 255]);
        assert!(paint.clear_layer(Channel::Emissive, 0).expect("clear"));
        assert!(!paint.channel_painted(Channel::Emissive));
        assert_eq!(
            &paint.composite(Channel::Emissive)[at..at + 4],
            &[0, 0, 0, 255]
        );
    }

    #[test]
    fn legacy_four_channel_metadata_loads_with_empty_new_channels() {
        let mut paint = cube_paint(64);
        let uv = covered_uv(&paint);
        for channel in [
            Channel::Base,
            Channel::Roughness,
            Channel::Metalness,
            Channel::Height,
        ] {
            let mut opts = options(channel);
            opts.radius = 0.2;
            opts.value = 0.4;
            opts.color = [10, 20, 30];
            paint
                .stroke(&opts, &[PaintDab { uv, pressure: 1.0 }])
                .expect("old channel stroke");
        }
        let full = paint.to_meta();
        assert_eq!(full.channels.len(), CHANNEL_COUNT);
        let mut legacy = full.clone();
        legacy.channels.truncate(LEGACY_CHANNEL_COUNT);
        let textures: HashMap<String, Vec<u8>> =
            paint.layer_pngs().expect("pngs").into_iter().collect();
        let restored = Paint::from_meta(&legacy, &textures).expect("legacy load");
        assert_eq!(restored, paint);
        assert!(!restored.channel_painted(Channel::Occlusion));
        assert!(!restored.channel_painted(Channel::Emissive));
        assert_eq!(
            restored.layer(Channel::Occlusion, 0).expect("layer").name,
            "Base"
        );
        let mut five = legacy.clone();
        five.channels.push(full.channels[4].clone());
        let error = Paint::from_meta(&five, &textures).expect_err("five channels");
        assert!(error.contains("6 channels"), "{error}");
    }

    #[test]
    fn clear_layer_and_clear_all_release_pixels() {
        let mut paint = cube_paint(64);
        let uv = covered_uv(&paint);
        let opts = options(Channel::Base);
        paint
            .stroke(&opts, &[PaintDab { uv, pressure: 1.0 }])
            .expect("stroke");
        assert!(paint.clear_layer(Channel::Base, 0).expect("clear"));
        assert!(paint.layer(Channel::Base, 0).expect("layer").is_empty());
        assert!(!paint.clear_layer(Channel::Base, 0).expect("clear again"));
        paint
            .stroke(&opts, &[PaintDab { uv, pressure: 1.0 }])
            .expect("stroke");
        assert!(paint.clear_all());
        assert!(!paint.clear_all());
    }

    #[test]
    fn vector_gradient_shapes_bake_pixel_values_at_the_pixel_centre() {
        let mut linear = vector_paint(8);
        add_vector_shape(
            &mut linear,
            Channel::Base,
            0,
            cover_rect(json!({
                "type": "linear",
                "from": [0.25, 0.0],
                "to": [0.75, 0.0],
                "stops": [
                    {"at": 0.0, "color": "#ff0000"},
                    {"at": 0.5, "color": "#00ff00"},
                    {"at": 1.0, "color": "#0000ff"}
                ]
            })),
        );
        let base = linear.composite(Channel::Base);
        let expected = [
            [255, 0, 0],
            [255, 0, 0],
            [191, 64, 0],
            [64, 191, 0],
            [0, 191, 64],
            [0, 64, 191],
            [0, 0, 255],
            [0, 0, 255],
        ];
        for y in 0..8 {
            for (x, rgb) in expected.iter().enumerate() {
                let at = (y * 8 + x) * 4;
                assert_eq!(&base[at..at + 3], rgb, "linear gradient at ({x}, {y})");
                assert_eq!(base[at + 3], 255);
            }
        }

        let mut radial = vector_paint(8);
        add_vector_shape(
            &mut radial,
            Channel::Base,
            0,
            cover_rect(json!({
                "type": "radial",
                "center": [0.5, 0.5],
                "radius": 0.25,
                "stops": [
                    {"at": 0.0, "color": "#000000"},
                    {"at": 1.0, "color": "#ffffff"}
                ]
            })),
        );
        let base = radial.composite(Channel::Base);
        let pixel = |x: usize, y: usize| -> [u8; 3] {
            let at = (y * 8 + x) * 4;
            [base[at], base[at + 1], base[at + 2]]
        };
        assert_eq!(pixel(3, 3), [90, 90, 90]);
        assert_eq!(pixel(4, 4), [90, 90, 90]);
        assert_eq!(pixel(3, 2), [202, 202, 202]);
        assert_eq!(pixel(2, 3), [202, 202, 202]);
        assert_eq!(
            pixel(3, 1),
            [255, 255, 255],
            "past the radius clamps to the last stop"
        );
        assert_eq!(pixel(0, 0), [255, 255, 255]);

        let mut scalar = vector_paint(8);
        add_vector_shape(
            &mut scalar,
            Channel::Height,
            0,
            cover_rect(json!({
                "type": "linear",
                "from": [0.0, 0.0],
                "to": [1.0, 0.0],
                "stops": [
                    {"at": 0.0, "value": 0.0},
                    {"at": 1.0, "value": 1.0}
                ]
            })),
        );
        let height = scalar.composite(Channel::Height);
        let scalar_row: Vec<u8> = (0..8).map(|x| height[x * 4]).collect();
        assert_eq!(scalar_row, vec![16, 48, 80, 112, 143, 175, 207, 239]);
        assert!(
            height
                .chunks(4)
                .all(|pixel| pixel[0] == pixel[1] && pixel[1] == pixel[2] && pixel[3] == 255)
        );
    }

    #[test]
    fn vector_preview_at_resolves_a_smaller_live_preview_copy() {
        let mut paint = vector_paint(128);
        add_vector_shape(
            &mut paint,
            Channel::Emissive,
            0,
            cover_rect(json!({"type": "solid", "color": "#ff0000"})),
        );
        paint
            .set_layer(Channel::Emissive, 0, None, None, Some(0.5))
            .expect("layer opacity");
        let preview = paint.vector_preview_at(64).expect("preview copy");
        assert_eq!(preview.resolution(), 64);
        assert_eq!(preview.mode(), PaintMode::Vector);
        assert_eq!(preview.coverage().len(), 64 * 64);
        assert_eq!(
            preview.preview_rgba(Channel::Emissive, 64),
            paint.preview_rgba(Channel::Emissive, 64)
        );
        assert_eq!(
            &preview.composite(Channel::Emissive)[..4],
            &[128, 0, 0, 255]
        );
        assert_eq!(
            paint.vector_preview_at(8).expect("clamped").resolution(),
            64
        );
        assert_eq!(
            paint.vector_preview_at(512).expect("clamped").resolution(),
            128
        );
        assert!(Paint::default().vector_preview_at(64).is_err());
    }

    #[test]
    fn vector_shape_edges_use_4x4_coverage_and_shape_opacity() {
        let mut paint = vector_paint(8);
        add_vector_shape(
            &mut paint,
            Channel::Emissive,
            0,
            json!({
                "kind": "rect",
                "center": [0.5, 0.5],
                "half_size": [0.15, 0.15],
                "rotation": 0.0,
                "fill": {"type": "solid", "color": "#ffffff"},
                "opacity": 1.0
            }),
        );
        let shape = &paint
            .vector_source()
            .layer(Channel::Emissive, 0)
            .expect("layer")
            .shapes[0];
        let center = |x: usize, y: usize| [(x as f32 + 0.5) / 8.0, (y as f32 + 0.5) / 8.0];
        assert_eq!(shape.coverage_at(center(3, 3), 8), 1.0);
        assert_eq!(shape.coverage_at(center(3, 2), 8), 0.25);
        assert_eq!(shape.coverage_at(center(2, 3), 8), 0.25);
        assert_eq!(shape.coverage_at(center(2, 2), 8), 0.0625);
        assert_eq!(shape.coverage_at(center(5, 3), 8), 0.25);
        assert_eq!(shape.coverage_at(center(6, 3), 8), 0.0);
        assert!(!shape.touches_pixel(center(6, 3), 8));
        assert!(!shape.touches_pixel(center(1, 3), 8));

        let map = paint.composite(Channel::Emissive);
        let pixel = |x: usize, y: usize| -> [u8; 4] {
            let at = (y * 8 + x) * 4;
            map[at..at + 4].try_into().expect("pixel")
        };
        assert_eq!(pixel(3, 3), [255, 255, 255, 255]);
        assert_eq!(pixel(3, 2), [64, 64, 64, 255]);
        assert_eq!(pixel(2, 3), [64, 64, 64, 255]);
        assert_eq!(pixel(2, 2), [16, 16, 16, 255]);
        assert_eq!(pixel(5, 3), [64, 64, 64, 255]);
        assert_eq!(
            pixel(6, 3),
            [0, 0, 0, 255],
            "outside the shape keeps the Emissive default"
        );
        assert_eq!(pixel(1, 3), [0, 0, 0, 255]);

        // Shape opacity multiplies partial coverage before compositing.
        let mut soft = vector_paint(8);
        add_vector_shape(
            &mut soft,
            Channel::Emissive,
            0,
            json!({
                "kind": "rect",
                "center": [0.5, 0.5],
                "half_size": [0.15, 0.15],
                "rotation": 0.0,
                "fill": {"type": "solid", "color": "#ffffff"},
                "opacity": 0.5
            }),
        );
        let map = soft.composite(Channel::Emissive);
        let soft_pixel = |x: usize, y: usize| -> [u8; 4] {
            let at = (y * 8 + x) * 4;
            map[at..at + 4].try_into().expect("pixel")
        };
        assert_eq!(soft_pixel(3, 3), [128, 128, 128, 255]);
        assert_eq!(soft_pixel(3, 2), [32, 32, 32, 255]);
        assert_eq!(soft_pixel(2, 2), [8, 8, 8, 255]);
        assert_eq!(soft_pixel(6, 3), [0, 0, 0, 255]);

        // Paint order inside one layer: later shapes cover earlier ones, and
        // opacity 0 shapes are skipped.
        let mut order = vector_paint(8);
        add_vector_shape(
            &mut order,
            Channel::Emissive,
            0,
            cover_rect(json!({"type": "solid", "color": "#0000ff"})),
        );
        let mut red = cover_rect(json!({"type": "solid", "color": "#ff0000"}));
        red["opacity"] = json!(0.5);
        add_vector_shape(&mut order, Channel::Emissive, 0, red);
        let mut hidden = cover_rect(json!({"type": "solid", "color": "#00ff00"}));
        hidden["opacity"] = json!(0.0);
        add_vector_shape(&mut order, Channel::Emissive, 0, hidden);
        let map = order.composite(Channel::Emissive);
        assert_eq!(
            &map[..4],
            &[128, 0, 128, 255],
            "later shapes cover earlier ones and opacity 0 is skipped"
        );
    }

    #[test]
    fn adjacent_opaque_vector_shapes_share_coverage_without_seams() {
        let two_rects = |left: &str, right: &str| -> Paint {
            let mut paint = vector_paint(8);
            add_vector_shape(
                &mut paint,
                Channel::Emissive,
                0,
                json!({
                    "kind": "rect",
                    "center": [0.225, 0.5],
                    "half_size": [0.225, 0.5],
                    "rotation": 0.0,
                    "fill": {"type": "solid", "color": left},
                    "opacity": 1.0
                }),
            );
            add_vector_shape(
                &mut paint,
                Channel::Emissive,
                0,
                json!({
                    "kind": "rect",
                    "center": [0.725, 0.5],
                    "half_size": [0.275, 0.5],
                    "rotation": 0.0,
                    "fill": {"type": "solid", "color": right},
                    "opacity": 1.0
                }),
            );
            paint
        };
        let pixel = |map: &[u8], x: usize, y: usize| -> [u8; 4] {
            let at = (y * 8 + x) * 4;
            map[at..at + 4].try_into().expect("pixel")
        };
        let same = two_rects("#ff0000", "#ff0000").composite(Channel::Emissive);
        assert_eq!(
            pixel(&same, 3, 4),
            [255, 0, 0, 255],
            "adjacent same-colour shapes fill the shared edge texel"
        );
        let mixed = two_rects("#ff0000", "#00ff00").composite(Channel::Emissive);
        assert_eq!(
            pixel(&mixed, 3, 4),
            [128, 128, 0, 255],
            "the shared edge texel keeps full coverage with both colours"
        );
        assert_eq!(pixel(&mixed, 2, 4), [255, 0, 0, 255]);
        assert_eq!(pixel(&mixed, 4, 4), [0, 255, 0, 255]);
    }

    #[test]
    fn vector_chart_edge_texels_keep_full_colour_and_alpha() {
        let resolution = 32;
        let uv = UvLayout {
            faces: vec![vec![[0.21, 0.29], [0.77, 0.29], [0.77, 0.83], [0.21, 0.83]]],
            corner_verts: Vec::new(),
        };
        let coverage = rasterize_coverage_from_uv(&uv, resolution).expect("chart coverage");
        let mut paint = Paint {
            mode: PaintMode::Vector,
            resolution,
            uv: shared_uv(uv),
            channels: std::array::from_fn(|_| ChannelStack::new()),
            vector: VectorPaint::new(),
            coverage: coverage_mask(coverage),
            coverage_cache: Arc::new(CoverageCache::default()),
        };
        add_vector_shape(
            &mut paint,
            Channel::Emissive,
            0,
            json!({
                "kind": "rect",
                "center": [0.25, 0.5],
                "half_size": [0.25, 0.5],
                "rotation": 0.0,
                "fill": {"type": "solid", "color": "#ff0000"},
                "opacity": 1.0
            }),
        );
        add_vector_shape(
            &mut paint,
            Channel::Emissive,
            0,
            json!({
                "kind": "rect",
                "center": [0.75, 0.5],
                "half_size": [0.25, 0.5],
                "rotation": 0.0,
                "fill": {"type": "solid", "color": "#00ff00"},
                "opacity": 1.0
            }),
        );
        let composite = paint.composite(Channel::Emissive);
        let preview = paint.preview_rgba(Channel::Emissive, resolution);
        let masks = rasterize_coverage_and_samples(paint.uv(), resolution)
            .expect("chart samples")
            .1;
        let mut boundary_texels = 0usize;
        for (index, &mask) in masks.iter().enumerate() {
            if paint.coverage()[index] == 0 {
                continue;
            }
            assert!(mask != 0, "covered texel {index} has no chart samples");
            if mask.count_ones() < 16 {
                boundary_texels += 1;
            }
            let at = index * 4;
            let rgb = [composite[at], composite[at + 1], composite[at + 2]];
            assert!(
                rgb == [255, 0, 0] || rgb == [0, 255, 0],
                "chart-edge texel {index} blends with the default: {rgb:?}"
            );
            assert_eq!(&composite[at..at + 4], &preview[at..at + 4]);
            assert_eq!(composite[at + 3], 255);
        }
        assert!(boundary_texels > 0, "the chart must cut partial texels");

        let mut soft = Paint {
            mode: PaintMode::Vector,
            resolution,
            uv: shared_uv(paint.uv().clone()),
            channels: std::array::from_fn(|_| ChannelStack::new()),
            vector: VectorPaint::new(),
            coverage: coverage_mask(
                rasterize_coverage_from_uv(paint.uv(), resolution).expect("coverage"),
            ),
            coverage_cache: Arc::new(CoverageCache::default()),
        };
        let mut translucent = cover_rect(json!({"type": "solid", "color": "#ff0000"}));
        translucent["opacity"] = json!(0.5);
        add_vector_shape(&mut soft, Channel::Emissive, 0, translucent);
        let soft_composite = soft.composite(Channel::Emissive);
        let soft_preview = soft.preview_rgba(Channel::Emissive, resolution);
        for (index, &covered) in soft.coverage().iter().enumerate() {
            if covered == 0 {
                continue;
            }
            let at = index * 4;
            assert_eq!(
                &soft_composite[at..at + 4],
                &[128, 0, 0, 255],
                "translucent chart-edge texel {index} keeps full coverage"
            );
            assert_eq!(&soft_composite[at..at + 4], &soft_preview[at..at + 4]);
        }
    }

    #[test]
    fn vector_layers_use_pixel_blend_modes_and_scalar_values() {
        let blend_paint = |base: &str, top: &str, mode: BlendMode, opacity: f32| -> [u8; 3] {
            let mut paint = vector_paint(8);
            add_vector_shape(
                &mut paint,
                Channel::Emissive,
                0,
                cover_rect(json!({"type": "solid", "color": base})),
            );
            add_vector_shape(
                &mut paint,
                Channel::Emissive,
                1,
                cover_rect(json!({"type": "solid", "color": top})),
            );
            paint
                .set_layer(Channel::Emissive, 1, None, Some(mode), Some(opacity))
                .expect("layer blend mode");
            let map = paint.composite(Channel::Emissive);
            [map[0], map[1], map[2]]
        };
        assert_eq!(
            blend_paint("#808080", "#808080", BlendMode::Normal, 1.0),
            [128, 128, 128]
        );
        assert_eq!(
            blend_paint("#808080", "#808080", BlendMode::Multiply, 1.0),
            [64, 64, 64]
        );
        assert_eq!(
            blend_paint("#808080", "#808080", BlendMode::Add, 1.0),
            [255, 255, 255]
        );
        assert_eq!(
            blend_paint("#404040", "#c0c0c0", BlendMode::Overlay, 1.0),
            [96, 96, 96]
        );
        assert_eq!(
            blend_paint("#c0c0c0", "#404040", BlendMode::Overlay, 1.0),
            [161, 161, 161]
        );
        assert_eq!(
            blend_paint("#808080", "#808080", BlendMode::Erase, 1.0),
            [0, 0, 0]
        );
        assert_eq!(
            blend_paint("#808080", "#ffffff", BlendMode::Normal, 0.5),
            [192, 192, 192]
        );
        assert_eq!(
            blend_paint("#808080", "#808080", BlendMode::Multiply, 0.5),
            [96, 96, 96]
        );
        assert_eq!(
            blend_paint("#808080", "#808080", BlendMode::Add, 0.5),
            [192, 192, 192]
        );
        assert_eq!(
            blend_paint("#808080", "#808080", BlendMode::Erase, 0.5),
            [64, 64, 64]
        );
        assert_eq!(
            blend_paint("#808080", "#ffffff", BlendMode::Normal, 0.0),
            [128, 128, 128],
            "layer opacity 0 is skipped"
        );

        // Scalar channels go through the same shape and layer math.
        let mut height = vector_paint(8);
        add_vector_shape(
            &mut height,
            Channel::Height,
            0,
            cover_rect(json!({"type": "solid", "value": 0.25})),
        );
        add_vector_shape(
            &mut height,
            Channel::Height,
            1,
            cover_rect(json!({"type": "solid", "value": 0.5})),
        );
        height
            .set_layer(Channel::Height, 1, None, Some(BlendMode::Normal), Some(0.5))
            .expect("height layer opacity");
        let map = height.composite(Channel::Height);
        assert_eq!(&map[..4], &[96, 96, 96, 255]);
        let preview = height.preview_rgba(Channel::Height, 8);
        assert_eq!(&preview[..4], &[96, 96, 96, 255]);
    }

    #[test]
    fn vector_bakes_clip_to_uv_coverage_and_bleed_four_pixels() {
        let uv = UvLayout {
            faces: vec![vec![[0.0, 0.0], [0.5, 0.0], [0.5, 1.0], [0.0, 1.0]]],
            corner_verts: Vec::new(),
        };
        let coverage = rasterize_coverage_from_uv(&uv, 16).expect("half-sheet coverage");
        let mut paint = Paint {
            mode: PaintMode::Vector,
            resolution: 16,
            uv: shared_uv(uv),
            channels: std::array::from_fn(|_| ChannelStack::new()),
            vector: VectorPaint::new(),
            coverage: coverage_mask(coverage),
            coverage_cache: Arc::new(CoverageCache::default()),
        };
        add_vector_shape(
            &mut paint,
            Channel::Emissive,
            0,
            cover_rect(json!({"type": "solid", "color": "#ffffff"})),
        );
        let covered: Vec<usize> = paint
            .coverage()
            .iter()
            .enumerate()
            .filter_map(|(index, value)| (*value != 0).then_some(index))
            .collect();
        assert_eq!(
            covered.len(),
            8 * 16,
            "the left half of the atlas is covered"
        );
        assert!(covered.iter().all(|index| index % 16 < 8));
        let map = paint.composite(Channel::Emissive);
        let row = 8;
        let pixel = |x: usize| -> [u8; 4] {
            let at = (row * 16 + x) * 4;
            map[at..at + 4].try_into().expect("pixel")
        };
        assert_eq!(
            pixel(0),
            [255, 255, 255, 255],
            "covered pixels show the shape"
        );
        assert_eq!(pixel(7), [255, 255, 255, 255]);
        for x in 8..=11 {
            assert_eq!(
                pixel(x),
                [255, 255, 255, 255],
                "bleed spreads 4 px past the UV coverage: x={x}"
            );
        }
        for x in 12..16 {
            assert_eq!(
                pixel(x),
                [0, 0, 0, 255],
                "pixels past the 4 px bleed keep the channel default: x={x}"
            );
        }
        let preview = paint.preview_rgba(Channel::Emissive, 16);
        let preview_pixel = |x: usize| -> [u8; 4] {
            let at = (row * 16 + x) * 4;
            preview[at..at + 4].try_into().expect("pixel")
        };
        assert_eq!(preview_pixel(7), [255, 255, 255, 255]);
        assert_eq!(
            preview_pixel(8),
            [0, 0, 0, 255],
            "the preview skips the bleed pass"
        );
    }
    #[test]
    fn vector_region_composite_matches_full_composite_and_padding() {
        let mut paint = vector_paint(64);
        add_vector_shape(
            &mut paint,
            Channel::Emissive,
            0,
            json!({
                "kind": "rect",
                "center": [0.3, 0.35],
                "half_size": [0.17, 0.21],
                "rotation": 0.0,
                "fill": {"type": "solid", "color": "#ff8000"},
                "opacity": 1.0
            }),
        );
        add_vector_shape(
            &mut paint,
            Channel::Emissive,
            1,
            json!({
                "kind": "circle",
                "center": [0.62, 0.58],
                "radius": 0.22,
                "fill": {"type": "solid", "color": "#00ff00"},
                "opacity": 0.5
            }),
        );
        add_vector_shape(
            &mut paint,
            Channel::Roughness,
            0,
            json!({
                "kind": "ellipse",
                "center": [0.5, 0.5],
                "radii": [0.3, 0.16],
                "rotation": 0.6,
                "fill": {"type": "solid", "value": 0.8},
                "opacity": 1.0
            }),
        );

        let res = 64usize;
        for channel in [Channel::Emissive, Channel::Base, Channel::Roughness] {
            let full = paint.composite(channel);
            let rects = [
                [0usize, 0usize, 64usize, 64usize],
                [0, 0, 1, 1],
                [5, 7, 9, 11],
                [0, 24, 4, 40],
                [60, 0, 4, 6],
                [14, 14, 5, 5],
                [63, 63, 1, 1],
            ];
            for [x, y, w, h] in rects {
                let region = paint
                    .composite_region_rgba(channel, x as u32, y as u32, w as u32, h as u32)
                    .expect("valid region");
                assert_eq!(region.len(), w * h * 4);
                for row in 0..h {
                    for col in 0..w {
                        let src = (row * w + col) * 4;
                        let dst = ((y + row) * res + x + col) * 4;
                        assert_eq!(
                            &region[src..src + 4],
                            &full[dst..dst + 4],
                            "{channel:?} region ({x},{y},{w},{h}) texel ({col},{row})"
                        );
                    }
                }
            }
        }
        assert_eq!(paint.composite_region_rgba(Channel::Base, 0, 0, 0, 4), None);
        assert_eq!(
            paint.composite_region_rgba(Channel::Base, 62, 62, 4, 4),
            None
        );
        assert_eq!(
            cube_paint(64).composite_region_rgba(Channel::Base, 0, 0, 4, 4),
            None,
            "Pixel paint has no Vector region composite"
        );

        // Half-sheet chart: bleed crosses the chart edge, and the region
        // composite copies the same bled pixels as the full composite.
        let uv = UvLayout {
            faces: vec![vec![[0.0, 0.0], [0.5, 0.0], [0.5, 1.0], [0.0, 1.0]]],
            corner_verts: Vec::new(),
        };
        let coverage = rasterize_coverage_from_uv(&uv, 16).expect("half-sheet coverage");
        let mut edge = Paint {
            mode: PaintMode::Vector,
            resolution: 16,
            uv: shared_uv(uv),
            channels: std::array::from_fn(|_| ChannelStack::new()),
            vector: VectorPaint::new(),
            coverage: coverage_mask(coverage),
            coverage_cache: Arc::new(CoverageCache::default()),
        };
        add_vector_shape(
            &mut edge,
            Channel::Emissive,
            0,
            json!({
                "kind": "rect",
                "center": [0.25, 0.5],
                "half_size": [0.25, 0.5],
                "rotation": 0.0,
                "fill": {"type": "solid", "color": "#ffffff"},
                "opacity": 1.0
            }),
        );
        let full = edge.composite(Channel::Emissive);
        for rect in [
            [6usize, 4usize, 8usize, 8usize],
            [9, 0, 3, 16],
            [0, 0, 15, 15],
        ] {
            let [x, y, w, h] = rect;
            let region = edge
                .composite_region_rgba(Channel::Emissive, x as u32, y as u32, w as u32, h as u32)
                .expect("region");
            for row in 0..h {
                for col in 0..w {
                    let src = (row * w + col) * 4;
                    let dst = ((y + row) * 16 + x + col) * 4;
                    assert_eq!(
                        &region[src..src + 4],
                        &full[dst..dst + 4],
                        "bleed region {rect:?}"
                    );
                }
            }
        }
        let pixel = |map: &[u8], x: usize, y: usize| -> [u8; 4] {
            let at = (y * 16 + x) * 4;
            map[at..at + 4].try_into().expect("pixel")
        };
        assert_eq!(pixel(&full, 11, 4), [255, 255, 255, 255]);
        assert_eq!(pixel(&full, 12, 4), [0, 0, 0, 255]);
    }

    #[test]
    fn vector_change_reports_shape_region_and_complex_edits() {
        let mut paint = vector_paint(64);
        let a = ShapeInput {
            kind: ShapeKind::Rect {
                center: [0.3, 0.3],
                half_size: [0.12, 0.1],
                rotation: 0.0,
            },
            fill: Fill::Solid(Value::Color([255, 0, 0])),
            opacity: 1.0,
        };
        let b = ShapeInput {
            kind: ShapeKind::Circle {
                center: [0.65, 0.6],
                radius: 0.14,
            },
            fill: Fill::Solid(Value::Color([0, 255, 0])),
            opacity: 1.0,
        };
        let id_a = paint
            .vector_mut()
            .unwrap()
            .add_shapes(Channel::Emissive, 0, std::slice::from_ref(&a))
            .expect("add a")[0];
        let id_b = paint
            .vector_mut()
            .unwrap()
            .add_shapes(Channel::Emissive, 0, std::slice::from_ref(&b))
            .expect("add b")[0];
        let base = ShapeInput {
            kind: ShapeKind::Circle {
                center: [0.5, 0.5],
                radius: 0.1,
            },
            fill: Fill::Solid(Value::Color([10, 20, 30])),
            opacity: 1.0,
        };
        paint
            .vector_mut()
            .unwrap()
            .add_shapes(Channel::Base, 0, std::slice::from_ref(&base))
            .expect("add base");

        assert_eq!(paint.vector_change(&paint.clone()), VectorChange::Unchanged);

        // Move shape A: the region is the union of its old and new bounds.
        let moved = ShapeInput {
            kind: ShapeKind::Rect {
                center: [0.4, 0.36],
                half_size: [0.12, 0.1],
                rotation: 0.0,
            },
            ..a.clone()
        };
        let mut preview = paint.clone();
        preview
            .vector_mut()
            .unwrap()
            .update_shape(id_a, &moved)
            .expect("move a");
        let old_bounds = a.kind.bounds();
        let new_bounds = moved.kind.bounds();
        let expected = [
            old_bounds[0].min(new_bounds[0]),
            old_bounds[1].min(new_bounds[1]),
            old_bounds[2].max(new_bounds[2]),
            old_bounds[3].max(new_bounds[3]),
        ];
        let change = preview.vector_change(&paint);
        assert_eq!(
            change,
            VectorChange::Region(Channel::Emissive, expected),
            "one moved shape gives its old and new bounds"
        );
        // Patching the old composite in that texel region equals the new one.
        let res = 64usize;
        let edge = |low: f32, high: f32| {
            let bleed = PADDING_PX as i64;
            let start =
                ((low * res as f32).floor() as i64 - 1 - bleed).clamp(0, res as i64 - 1) as usize;
            let end =
                ((high * res as f32).floor() as i64 + 2 + bleed).clamp(0, res as i64) as usize;
            (start, end)
        };
        let (x0, x1) = edge(expected[0], expected[2]);
        let (y0, y1) = edge(expected[1], expected[3]);
        let old_full = paint.composite(Channel::Emissive);
        let new_full = preview.composite(Channel::Emissive);
        let region = preview
            .composite_region_rgba(
                Channel::Emissive,
                x0 as u32,
                y0 as u32,
                (x1 - x0) as u32,
                (y1 - y0) as u32,
            )
            .expect("region");
        let mut patched = old_full.clone();
        for y in y0..y1 {
            for x in x0..x1 {
                let src = ((y - y0) * (x1 - x0) + (x - x0)) * 4;
                let dst = (y * res + x) * 4;
                patched[dst..dst + 4].copy_from_slice(&region[src..src + 4]);
            }
        }
        assert_eq!(patched, new_full, "region patch matches the moved shape");

        // Adding and removing a shape report that shape's bounds.
        let mut added = paint.clone();
        added
            .vector_mut()
            .unwrap()
            .add_shapes(Channel::Emissive, 2, std::slice::from_ref(&b))
            .expect("add");
        assert_eq!(
            added.vector_change(&paint),
            VectorChange::Region(Channel::Emissive, b.kind.bounds())
        );
        let mut removed = paint.clone();
        removed
            .vector_mut()
            .unwrap()
            .remove_shape(id_b)
            .expect("remove");
        assert_eq!(
            removed.vector_change(&paint),
            VectorChange::Region(Channel::Emissive, b.kind.bounds())
        );

        // Layer property edits and multi-channel edits need a full composite.
        let mut opacity = paint.clone();
        opacity
            .set_layer(Channel::Emissive, 0, None, None, Some(0.5))
            .expect("opacity");
        assert_eq!(opacity.vector_change(&paint), VectorChange::Complex);
        let mut both = preview.clone();
        both.vector_mut()
            .unwrap()
            .add_shapes(Channel::Base, 1, std::slice::from_ref(&base))
            .expect("base add");
        assert_eq!(both.vector_change(&paint), VectorChange::Complex);
        let pixel = cube_paint(64);
        assert_eq!(pixel.vector_change(&pixel.clone()), VectorChange::Complex);

        // The region rect covers the changed texels plus the bleed margin.
        let (x, y, w, h) = paint.vector_region_rect(b.kind.bounds());
        let bleed = PADDING_PX;
        let b_bounds = b.kind.bounds();
        assert_eq!(
            x,
            ((b_bounds[0] * res as f32).floor() as u32).saturating_sub(1 + bleed)
        );
        assert_eq!(
            y,
            ((b_bounds[1] * res as f32).floor() as u32).saturating_sub(1 + bleed)
        );
        assert_eq!(
            x + w,
            ((b_bounds[2] * res as f32).floor() as u32 + 2 + bleed).min(res as u32)
        );
        assert_eq!(
            y + h,
            ((b_bounds[3] * res as f32).floor() as u32 + 2 + bleed).min(res as u32)
        );
        assert_eq!(
            paint.vector_region_rect([f32::NAN, 0.0, 0.5, 0.5]),
            (0, 0, 0, 0)
        );
    }
}
