//! GLB import and export.
//!
//! Import reads positions and indices of every triangle primitive; materials,
//! UVs, node transforms and sparse accessors are out. Export bakes polygon
//! faces into ear-clipped triangles with soft normals from the mesh shade angle
//! and edge overrides, and rebuilds hair guides into ribbon triangles. It
//! writes the mesh and, when present, the hair as two meshes and primitives
//! with PBR materials; hair is double-sided (`baseColorFactor`,
//! `roughnessFactor`). An active paint layer adds `TEXCOORD_0`, `TANGENT` and
//! embedded base colour, metallic-roughness (or ORM with occlusion) and normal
//! PNG textures, plus an sRGB emissive PNG when emissive is painted. Skin data
//! and animation clips are not exported yet.
//!
//! `write_container` is the inverse, used by the tests and by tools that need to
//! build a small GLB by hand.

use std::collections::HashMap;

use glam::{Vec2, Vec3};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::bake;
use crate::hair::Hair;
use crate::material::{MESH_BASE_COLOR, MESH_ROUGHNESS};
use crate::mesh::{Mesh, Polys};
use crate::paint::{self, Paint};
use crate::tri::TriMesh;

/// `glTF` in little-endian byte order.
const MAGIC: u32 = 0x4654_6C67;
const CHUNK_JSON: u32 = 0x4E4F_534A;
const CHUNK_BIN: u32 = 0x004E_4942;
const VERSION: u32 = 2;

/// Primitive mode 4 is a triangle list, the only one this importer reads.
const TRIANGLES: u32 = 4;

const FLOAT: u32 = 5126;
const UNSIGNED_BYTE: u32 = 5121;
const UNSIGNED_SHORT: u32 = 5123;
const UNSIGNED_INT: u32 = 5125;

#[derive(Deserialize)]
struct Gltf {
    #[serde(default)]
    meshes: Vec<GltfMesh>,
    #[serde(default)]
    accessors: Vec<Accessor>,
    #[serde(default, rename = "bufferViews")]
    buffer_views: Vec<BufferView>,
}

#[derive(Deserialize)]
struct GltfMesh {
    #[serde(default)]
    primitives: Vec<Primitive>,
}

#[derive(Deserialize)]
struct Primitive {
    #[serde(default)]
    attributes: HashMap<String, usize>,
    #[serde(default)]
    indices: Option<usize>,
    #[serde(default)]
    mode: Option<u32>,
}

#[derive(Deserialize)]
struct Accessor {
    #[serde(rename = "componentType")]
    component_type: u32,
    count: usize,
    #[serde(rename = "bufferView")]
    buffer_view: Option<usize>,
    #[serde(rename = "byteOffset", default)]
    byte_offset: usize,
    #[serde(default)]
    sparse: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct BufferView {
    #[serde(rename = "byteOffset", default)]
    byte_offset: usize,
    #[serde(rename = "byteStride", default)]
    byte_stride: Option<usize>,
}

/// Build a GLB container from a JSON chunk and a BIN chunk.
pub fn write_container(json: &str, bin: &[u8]) -> Vec<u8> {
    let mut json = json.as_bytes().to_vec();
    pad(&mut json, b' ');
    let mut bin = bin.to_vec();
    pad(&mut bin, 0);
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&MAGIC.to_le_bytes());
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(&CHUNK_JSON.to_le_bytes());
    out.extend_from_slice(&json);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&CHUNK_BIN.to_le_bytes());
    out.extend_from_slice(&bin);
    out
}

/// Import the meshes of a GLB file into one half-edge mesh.
pub fn import(bytes: &[u8]) -> Result<Mesh, String> {
    let (json, bin) = container(bytes)?;
    let gltf: Gltf = serde_json::from_slice(json).map_err(|e| format!("bad glTF JSON: {e}"))?;
    let bin = bin.unwrap_or(&[]);

    let mut polys = Polys::new(Vec::new(), Vec::new());
    for mesh in &gltf.meshes {
        for primitive in &mesh.primitives {
            let mode = primitive.mode.unwrap_or(TRIANGLES);
            if mode != TRIANGLES {
                return Err(format!(
                    "primitive mode {mode} is not a triangle list; only triangles import"
                ));
            }
            let position_index = *primitive
                .attributes
                .get("POSITION")
                .ok_or("a primitive has no POSITION attribute")?;
            let positions = read_vec3(bin, &gltf, position_index)?;
            let base = polys.positions.len() as u32;
            let count = positions.len() as u32;
            polys.positions.extend(positions);

            let indices = match primitive.indices {
                Some(index) => read_scalar(bin, &gltf, index)?,
                None => (0..count).collect(),
            };
            if !indices.len().is_multiple_of(3) {
                return Err(format!(
                    "a primitive has {} indices, which is not a whole number of triangles",
                    indices.len()
                ));
            }
            for tri in indices.as_chunks::<3>().0 {
                if tri.iter().any(|i| *i >= count) {
                    return Err("an index points past the end of its positions".into());
                }
                polys
                    .faces
                    .push(vec![base + tri[0], base + tri[1], base + tri[2]]);
            }
        }
    }

    if polys.faces.is_empty() {
        return Err("the file has no triangles".into());
    }
    // Split vertices repeat a position; weld them so the mesh has real edges.
    polys.weld_close(1e-6);
    polys.drop_degenerate();
    polys
        .to_mesh()
        .map_err(|e| format!("the import does not make a valid mesh: {e}"))
}

/// Read a GLB file and import it.
pub fn import_file(path: &std::path::Path) -> Result<Mesh, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    import(&bytes)
}

/// Material name for the mesh primitive.
pub const MESH_MATERIAL: &str = "Mesh";
/// Material name for the hair ribbon primitive.
pub const HAIR_MATERIAL: &str = "Hair";

/// Bake the mesh polygons and hair guides, then export them as a GLB container.
///
/// Mesh faces are triangulated with ear clipping so concave faces keep their
/// shape; normals follow the mesh shade angle and edge overrides. Hair is
/// appended as a second mesh and
/// primitive with its own material: `doubleSided: true`, `baseColorFactor`
/// converted from the sRGB hair colour, `metallicFactor: 0.0` and
/// `roughnessFactor` from the hair settings.
pub fn export(mesh: &Mesh, hair: &Hair) -> Result<Vec<u8>, String> {
    export_with_paint(mesh, hair, None)
}

/// Bake and export a GLB, embedding paint textures when the paint is active.
///
/// A painted mesh gets `TEXCOORD_0`, `TANGENT`, an embedded sRGB base colour
/// PNG, a metallic-roughness PNG (G roughness, B metalness) and a normal map
/// baked from the height channel (glTF/OpenGL +Y up). When the occlusion
/// channel is painted the metallic-roughness image becomes an ORM map (R
/// occlusion, G roughness, B metalness) and the material adds
/// `occlusionTexture`; a painted emissive channel adds an embedded sRGB
/// emissive PNG, `emissiveTexture` and `emissiveFactor: [1, 1, 1]`.
pub fn export_with_paint(
    mesh: &Mesh,
    hair: &Hair,
    paint: Option<&Paint>,
) -> Result<Vec<u8>, String> {
    export_with_paint_at(mesh, hair, paint, None)
}

/// Bake and export a GLB at an optional Vector bake side.
pub fn export_with_paint_at(
    mesh: &Mesh,
    hair: &Hair,
    paint: Option<&Paint>,
    bake_resolution: Option<u32>,
) -> Result<Vec<u8>, String> {
    let baked = bake::bake_with_paint_at(mesh, hair, paint, bake_resolution)
        .map_err(|problem| format!("cannot export GLB: {problem}"))?;
    let mesh_tri = baked.mesh;
    let hair_tri = baked.hair;
    if mesh_tri.is_empty() && hair_tri.is_empty() {
        return Err("nothing to export: the mesh and hair are empty".into());
    }

    let mut bin = Vec::new();
    let mut buffer_views = Vec::new();
    let mut accessors = Vec::new();
    let mut materials = Vec::new();
    let mut meshes = Vec::new();
    let mut nodes = Vec::new();
    let mut images = Vec::new();
    let mut textures = Vec::new();
    let mut samplers = Vec::new();

    if !mesh_tri.is_empty() {
        let material = materials.len();
        if let Some(maps) = &baked.paint {
            let res = maps.resolution;
            let base_png = paint::encode_png_rgba(res, res, &maps.base)?;
            let mr_png = if maps.occlusion.is_some() {
                paint::encode_png_rgba(res, res, &maps.orm_rgba())?
            } else {
                paint::encode_png_rgba(res, res, &maps.metallic_roughness)?
            };
            let normal_png = paint::encode_png_rgba(res, res, &maps.normal)?;
            let emissive_png = maps
                .emissive
                .as_ref()
                .map(|emissive| paint::encode_png_rgba(res, res, emissive))
                .transpose()?;
            let base_image = push_image(&mut bin, &mut buffer_views, &mut images, &base_png);
            let mr_image = push_image(&mut bin, &mut buffer_views, &mut images, &mr_png);
            let normal_image = push_image(&mut bin, &mut buffer_views, &mut images, &normal_png);
            let emissive_image = emissive_png
                .as_deref()
                .map(|png| push_image(&mut bin, &mut buffer_views, &mut images, png));
            samplers.push(json!({
                "magFilter": 9729,
                "minFilter": 9987,
                "wrapS": 33071,
                "wrapT": 33071
            }));
            let base_texture = textures.len();
            textures.push(json!({"source": base_image, "sampler": 0}));
            let mr_texture = textures.len();
            textures.push(json!({"source": mr_image, "sampler": 0}));
            let normal_texture = textures.len();
            textures.push(json!({"source": normal_image, "sampler": 0}));
            let emissive_texture = emissive_image.map(|image| {
                let texture = textures.len();
                textures.push(json!({"source": image, "sampler": 0}));
                texture
            });
            let mut material = json!({
                "name": MESH_MATERIAL,
                "pbrMetallicRoughness": {
                    "baseColorTexture": {"index": base_texture},
                    "metallicRoughnessTexture": {"index": mr_texture},
                    "metallicFactor": 1.0,
                    "roughnessFactor": 1.0
                },
                "normalTexture": {"index": normal_texture}
            });
            if maps.occlusion.is_some() {
                material["occlusionTexture"] = json!({"index": mr_texture});
            }
            if let Some(emissive_texture) = emissive_texture {
                material["emissiveTexture"] = json!({"index": emissive_texture});
                material["emissiveFactor"] = json!([1.0, 1.0, 1.0]);
            }
            materials.push(material);
        } else {
            materials.push(json!({
                "name": MESH_MATERIAL,
                "pbrMetallicRoughness": {
                    "baseColorFactor": [
                        MESH_BASE_COLOR[0],
                        MESH_BASE_COLOR[1],
                        MESH_BASE_COLOR[2],
                        1.0
                    ],
                    "metallicFactor": 0.0,
                    "roughnessFactor": MESH_ROUGHNESS
                }
            }));
        }
        let tangents = (!mesh_tri.uvs.is_empty()
            && mesh_tri.uvs.len() == mesh_tri.positions.len()
            && mesh_tri.normals.len() == mesh_tri.positions.len())
        .then(|| compute_tangents(&mesh_tri));
        let primitive = push_primitive(
            &mut bin,
            &mut buffer_views,
            &mut accessors,
            &mesh_tri,
            material,
            tangents.as_deref(),
        );
        let mesh_index = meshes.len();
        meshes.push(json!({"name": "Mesh", "primitives": [primitive]}));
        nodes.push(json!({"name": "Mesh", "mesh": mesh_index}));
    }

    if !hair_tri.is_empty() {
        let color = hair.settings().color;
        let material = materials.len();
        materials.push(json!({
            "name": HAIR_MATERIAL,
            "doubleSided": true,
            "pbrMetallicRoughness": {
                "baseColorFactor": [
                    srgb_to_linear(color[0]),
                    srgb_to_linear(color[1]),
                    srgb_to_linear(color[2]),
                    1.0
                ],
                "metallicFactor": 0.0,
                "roughnessFactor": hair.settings().roughness
            }
        }));
        let primitive = push_primitive(
            &mut bin,
            &mut buffer_views,
            &mut accessors,
            &hair_tri,
            material,
            None,
        );
        let mesh_index = meshes.len();
        meshes.push(json!({"name": "Hair", "primitives": [primitive]}));
        nodes.push(json!({"name": "Hair", "mesh": mesh_index}));
    }

    let mut root = json!({
        "asset": {"version": "2.0", "generator": "SIMP"},
        "scene": 0,
        "scenes": [{"nodes": (0..nodes.len()).collect::<Vec<usize>>()}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": materials,
        "accessors": accessors,
        "bufferViews": buffer_views,
        "buffers": [{"byteLength": bin.len()}],
    });
    if !images.is_empty() {
        root["images"] = json!(images);
        root["textures"] = json!(textures);
        root["samplers"] = json!(samplers);
    }
    let json_text =
        serde_json::to_string(&root).map_err(|error| format!("cannot write glTF JSON: {error}"))?;
    Ok(write_container(&json_text, &bin))
}

/// Write a GLB file with mesh triangles and hair ribbons.
pub fn export_file(path: &std::path::Path, mesh: &Mesh, hair: &Hair) -> Result<(), String> {
    let bytes = export(mesh, hair)?;
    std::fs::write(path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Write a GLB file, embedding paint textures when the paint is active.
pub fn export_file_with_paint(
    path: &std::path::Path,
    mesh: &Mesh,
    hair: &Hair,
    paint: Option<&Paint>,
) -> Result<(), String> {
    export_file_with_paint_at(path, mesh, hair, paint, None)
}

/// Write a GLB file at an optional Vector bake side.
pub fn export_file_with_paint_at(
    path: &std::path::Path,
    mesh: &Mesh,
    hair: &Hair,
    paint: Option<&Paint>,
    bake_resolution: Option<u32>,
) -> Result<(), String> {
    let bytes = export_with_paint_at(mesh, hair, paint, bake_resolution)?;
    std::fs::write(path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

fn push_image(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    images: &mut Vec<Value>,
    png: &[u8],
) -> usize {
    pad(bin, 0);
    let start = bin.len();
    bin.extend_from_slice(png);
    let length = bin.len() - start;
    buffer_views.push(json!({
        "buffer": 0,
        "byteOffset": start,
        "byteLength": length
    }));
    let view = buffer_views.len() - 1;
    images.push(json!({"bufferView": view, "mimeType": "image/png"}));
    images.len() - 1
}

fn srgb_to_linear(channel: u8) -> f32 {
    crate::material::srgb_to_linear(channel as f32 / 255.0)
}

/// Compute glTF tangents for a triangle mesh with positions, normals and UVs.
///
/// The tangent points along +U. The bitangent is `cross(normal, tangent) * w`
/// and points along the normal map's +Y (up in the image), which is `-dP/dv`
/// because glTF texture coordinates run down the image.
fn compute_tangents(tri: &TriMesh) -> Vec<[f32; 4]> {
    let count = tri.positions.len();
    if tri.uvs.len() != count {
        return vec![[1.0, 0.0, 0.0, 1.0]; count];
    }
    let mut tangent_sum = vec![Vec3::ZERO; count];
    let mut up_sum = vec![Vec3::ZERO; count];
    for triangle in tri.indices.as_chunks::<3>().0 {
        let [i0, i1, i2] = *triangle;
        let (i0, i1, i2) = (i0 as usize, i1 as usize, i2 as usize);
        if i0 >= count || i1 >= count || i2 >= count {
            continue;
        }
        let p0 = Vec3::from_array(tri.positions[i0]);
        let p1 = Vec3::from_array(tri.positions[i1]);
        let p2 = Vec3::from_array(tri.positions[i2]);
        let uv0 = Vec2::from_array(tri.uvs[i0]);
        let uv1 = Vec2::from_array(tri.uvs[i1]);
        let uv2 = Vec2::from_array(tri.uvs[i2]);
        let e1 = p1 - p0;
        let e2 = p2 - p0;
        let duv1 = uv1 - uv0;
        let duv2 = uv2 - uv0;
        let det = duv1.x * duv2.y - duv2.x * duv1.y;
        if det.abs() < 1e-12 {
            continue;
        }
        let r = 1.0 / det;
        let dp_du = (e1 * duv2.y - e2 * duv1.y) * r;
        let dp_dv = (e2 * duv1.x - e1 * duv2.x) * r;
        let up = -dp_dv;
        for index in [i0, i1, i2] {
            tangent_sum[index] += dp_du;
            up_sum[index] += up;
        }
    }
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let normal = tri
            .normals
            .get(index)
            .copied()
            .map(Vec3::from_array)
            .unwrap_or(Vec3::Z)
            .normalize_or_zero();
        let normal = if normal.length_squared() < 0.5 {
            Vec3::Z
        } else {
            normal
        };
        let mut tangent = tangent_sum[index] - normal * normal.dot(tangent_sum[index]);
        if tangent.length_squared() < 1e-12 {
            let axis = if normal.x.abs() < 0.9 {
                Vec3::X
            } else {
                Vec3::Y
            };
            tangent = normal.cross(axis);
        }
        let tangent = tangent.normalize_or_zero();
        let tangent = if tangent.length_squared() < 0.5 {
            Vec3::X
        } else {
            tangent
        };
        let cross = normal.cross(tangent);
        let w = if cross.dot(up_sum[index]) >= 0.0 {
            1.0
        } else {
            -1.0
        };
        out.push([tangent.x, tangent.y, tangent.z, w]);
    }
    out
}

fn push_primitive(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    tri: &TriMesh,
    material: usize,
    tangents: Option<&[[f32; 4]]>,
) -> Value {
    let count = tri.positions.len();
    let position_view = push_floats::<3>(bin, buffer_views, &tri.positions);
    let (min, max) = position_bounds(&tri.positions);
    accessors.push(json!({
        "bufferView": position_view,
        "componentType": FLOAT,
        "count": count,
        "type": "VEC3",
        "min": min,
        "max": max
    }));
    let position_accessor = accessors.len() - 1;

    let normal_view = push_floats::<3>(bin, buffer_views, &tri.normals);
    accessors.push(json!({
        "bufferView": normal_view,
        "componentType": FLOAT,
        "count": count,
        "type": "VEC3"
    }));
    let normal_accessor = accessors.len() - 1;

    let tangent_accessor = if let Some(tangents) = tangents.filter(|values| values.len() == count) {
        let tangent_view = push_floats::<4>(bin, buffer_views, tangents);
        accessors.push(json!({
            "bufferView": tangent_view,
            "componentType": FLOAT,
            "count": count,
            "type": "VEC4"
        }));
        Some(accessors.len() - 1)
    } else {
        None
    };

    let uv_accessor = if tri.uvs.len() == count && !tri.uvs.is_empty() {
        let uv_view = push_floats::<2>(bin, buffer_views, &tri.uvs);
        accessors.push(json!({
            "bufferView": uv_view,
            "componentType": FLOAT,
            "count": count,
            "type": "VEC2"
        }));
        Some(accessors.len() - 1)
    } else {
        None
    };

    pad(bin, 0);
    let index_start = bin.len();
    for index in &tri.indices {
        bin.extend_from_slice(&index.to_le_bytes());
    }
    let index_length = bin.len() - index_start;
    buffer_views.push(json!({
        "buffer": 0,
        "byteOffset": index_start,
        "byteLength": index_length,
        "target": 34963
    }));
    let index_view = buffer_views.len() - 1;
    accessors.push(json!({
        "bufferView": index_view,
        "componentType": UNSIGNED_INT,
        "count": tri.indices.len(),
        "type": "SCALAR"
    }));
    let index_accessor = accessors.len() - 1;

    let mut attributes = json!({
        "POSITION": position_accessor,
        "NORMAL": normal_accessor
    });
    if let Some(tangent_accessor) = tangent_accessor {
        attributes["TANGENT"] = json!(tangent_accessor);
    }
    if let Some(uv_accessor) = uv_accessor {
        attributes["TEXCOORD_0"] = json!(uv_accessor);
    }
    json!({
        "attributes": attributes,
        "indices": index_accessor,
        "material": material,
        "mode": TRIANGLES
    })
}

fn push_floats<const N: usize>(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    values: &[[f32; N]],
) -> usize {
    pad(bin, 0);
    let start = bin.len();
    for value in values {
        for channel in value {
            bin.extend_from_slice(&channel.to_le_bytes());
        }
    }
    let length = bin.len() - start;
    buffer_views.push(json!({
        "buffer": 0,
        "byteOffset": start,
        "byteLength": length,
        "target": 34962
    }));
    buffer_views.len() - 1
}

fn position_bounds(positions: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for position in positions {
        for axis in 0..3 {
            min[axis] = min[axis].min(position[axis]);
            max[axis] = max[axis].max(position[axis]);
        }
    }
    (min, max)
}

/// Pad a chunk to a whole number of four-byte words.
fn pad(bytes: &mut Vec<u8>, filler: u8) {
    while !bytes.len().is_multiple_of(4) {
        bytes.push(filler);
    }
}

fn u32_at(data: &[u8], at: usize) -> Result<u32, String> {
    let bytes = data
        .get(at..at + 4)
        .ok_or("the GLB ends in the middle of a field")?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// Split a GLB into its JSON and BIN chunks.
fn container(data: &[u8]) -> Result<(&[u8], Option<&[u8]>), String> {
    if data.len() < 12 {
        return Err("the file is too short to be a GLB".into());
    }
    if u32_at(data, 0)? != MAGIC {
        return Err("not a GLB file (bad magic number)".into());
    }
    let version = u32_at(data, 4)?;
    if version != VERSION {
        return Err(format!("GLB version {version} is not supported; 2 is"));
    }
    let mut json = None;
    let mut bin = None;
    let mut offset = 12;
    while offset + 8 <= data.len() {
        let length = u32_at(data, offset)? as usize;
        let kind = u32_at(data, offset + 4)?;
        let start = offset + 8;
        let end = start
            .checked_add(length)
            .filter(|end| *end <= data.len())
            .ok_or("a GLB chunk runs past the end of the file")?;
        match kind {
            CHUNK_JSON => json = Some(&data[start..end]),
            CHUNK_BIN => bin = Some(&data[start..end]),
            _ => {}
        }
        offset = end;
    }
    let json = json.ok_or("the GLB has no JSON chunk")?;
    Ok((json, bin))
}

/// The bytes of one accessor, its record, and the stride between elements.
///
/// The slice stops at the last element, so a reader never runs off the end.
fn accessor<'a>(
    bin: &'a [u8],
    gltf: &'a Gltf,
    index: usize,
    width: usize,
) -> Result<(&'a [u8], &'a Accessor, usize), String> {
    let acc = gltf
        .accessors
        .get(index)
        .ok_or_else(|| format!("accessor {index} is missing"))?;
    if acc.sparse.is_some() {
        return Err("sparse accessors are not supported".into());
    }
    let view = gltf
        .buffer_views
        .get(acc.buffer_view.ok_or("an accessor has no bufferView")?)
        .ok_or("a bufferView is missing")?;
    let stride = view.byte_stride.unwrap_or(width);
    if stride < width {
        return Err("a bufferView stride is smaller than its element".into());
    }
    let start = view.byte_offset + acc.byte_offset;
    let end = acc
        .count
        .checked_mul(stride)
        .and_then(|len| start.checked_add(len))
        .filter(|end| *end <= bin.len())
        .ok_or("an accessor runs past the BIN chunk")?;
    Ok((&bin[start..end], acc, stride))
}

fn read_vec3(bin: &[u8], gltf: &Gltf, index: usize) -> Result<Vec<Vec3>, String> {
    let (data, acc, stride) = accessor(bin, gltf, index, 12)?;
    if acc.component_type != FLOAT {
        return Err(format!(
            "POSITION has component type {}, not FLOAT",
            acc.component_type
        ));
    }
    Ok(data
        .chunks_exact(stride)
        .map(|vertex| {
            let mut xyz = [0.0f32; 3];
            for (slot, word) in xyz.iter_mut().zip(vertex.as_chunks::<4>().0) {
                *slot = f32::from_le_bytes(*word);
            }
            Vec3::from_array(xyz)
        })
        .collect())
}

fn read_scalar(bin: &[u8], gltf: &Gltf, index: usize) -> Result<Vec<u32>, String> {
    let component = gltf
        .accessors
        .get(index)
        .ok_or_else(|| format!("accessor {index} is missing"))?
        .component_type;
    let width = match component {
        UNSIGNED_BYTE => 1,
        UNSIGNED_SHORT => 2,
        UNSIGNED_INT => 4,
        other => return Err(format!("index component type {other} is not supported")),
    };
    let (data, _, stride) = accessor(bin, gltf, index, width)?;
    Ok(data
        .chunks_exact(stride)
        .map(|index| match component {
            UNSIGNED_BYTE => index[0] as u32,
            UNSIGNED_SHORT => u16::from_le_bytes([index[0], index[1]]) as u32,
            _ => u32::from_le_bytes([index[0], index[1], index[2], index[3]]),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::validate;

    fn fill_paint(paint: &mut Paint, channel: crate::Channel, color: [u8; 3], value: f32) {
        paint
            .fill(&crate::PaintFillOptions {
                channel,
                layer: 0,
                color,
                value,
                erase: false,
                invert: false,
                uv: None,
            })
            .expect("fill");
    }

    fn texture_pixels(json: &Value, bin: &[u8], texture: usize) -> Vec<u8> {
        let source = json["textures"][texture]["source"]
            .as_u64()
            .expect("source") as usize;
        let view = json["images"][source]["bufferView"].as_u64().expect("view") as usize;
        let offset = json["bufferViews"][view]["byteOffset"]
            .as_u64()
            .expect("offset") as usize;
        let length = json["bufferViews"][view]["byteLength"]
            .as_u64()
            .expect("length") as usize;
        let (w, h, rgba) = paint::decode_png_rgba(&bin[offset..offset + length]).expect("decode");
        assert_eq!((w, h), (64, 64));
        rgba
    }

    /// Two triangles that share an edge, as four split vertices.
    fn quad_json() -> &'static str {
        r#"{
            "asset": {"version": "2.0"},
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
            "accessors": [
                {"componentType": 5126, "count": 4, "type": "VEC3", "bufferView": 0},
                {"componentType": 5123, "count": 6, "type": "SCALAR", "bufferView": 1}
            ],
            "bufferViews": [
                {"buffer": 0, "byteOffset": 0, "byteLength": 48},
                {"buffer": 0, "byteOffset": 48, "byteLength": 12}
            ]
        }"#
    }

    fn quad_bin() -> Vec<u8> {
        let corners = [
            [0.0f32, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
        ];
        let mut bin = Vec::new();
        for corner in corners {
            for value in corner {
                bin.extend_from_slice(&value.to_le_bytes());
            }
        }
        // Split vertices: the two triangles do not share indices, only positions.
        for index in [0u16, 1, 2, 0, 2, 3] {
            bin.extend_from_slice(&index.to_le_bytes());
        }
        bin
    }

    #[test]
    fn a_quad_imports_as_two_faces() {
        let glb = write_container(quad_json(), &quad_bin());
        let mesh = import(&glb).expect("import");
        assert_eq!(mesh.face_count(), 2);
        assert_eq!(mesh.triangle_count(), 2);
        assert_eq!(mesh.vert_count(), 4, "the shared corners weld");
        assert!(validate::check(&mesh).is_ok());
    }

    #[test]
    fn the_bin_chunk_may_be_missing_when_indices_are_not_used() {
        let json = r#"{
            "asset": {"version": "2.0"},
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
            "accessors": [{"componentType": 5126, "count": 3, "type": "VEC3", "bufferView": 0}],
            "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 36}]
        }"#;
        let bin: Vec<u8> = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let mesh = import(&write_container(json, &bin)).expect("import");
        assert_eq!(mesh.face_count(), 1);
    }

    #[test]
    fn a_bad_container_is_refused_with_a_reason() {
        assert!(import(&[]).unwrap_err().contains("too short"));
        assert!(import(&[0u8; 12]).unwrap_err().contains("magic"));
        let mut glb = write_container(quad_json(), &quad_bin());
        glb.truncate(glb.len() - 4);
        assert!(import(&glb).is_err());
        assert!(
            import(&write_container("{}", &[]))
                .unwrap_err()
                .contains("no triangles")
        );
    }

    #[test]
    fn a_strided_buffer_view_reads_the_right_vertices() {
        // Each vertex is 16 bytes: 12 of position and 4 of padding.
        let mut bin = Vec::new();
        for corner in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0]] {
            for value in corner {
                bin.extend_from_slice(&value.to_le_bytes());
            }
            bin.extend_from_slice(&0u32.to_le_bytes());
        }
        let json = r#"{
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
            "accessors": [{"componentType": 5126, "count": 3, "type": "VEC3", "bufferView": 0}],
            "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 48, "byteStride": 16}]
        }"#;
        let mesh = import(&write_container(json, &bin)).expect("import");
        assert_eq!(mesh.face_count(), 1);
        let (min, max) = mesh.bounds().expect("bounds");
        assert_eq!(min, Vec3::ZERO);
        assert_eq!(max, Vec3::new(1.0, 0.0, 1.0));
    }

    #[test]
    fn a_non_triangle_primitive_says_so() {
        let json = quad_json().replace("\"attributes\"", "\"mode\": 1, \"attributes\"");
        let err = import(&write_container(&json, &quad_bin())).unwrap_err();
        assert!(err.contains("triangle list"), "{err}");
    }

    fn cube_with_hair() -> (Mesh, Hair) {
        use crate::hair::HairSettings;
        use crate::mesh::{FaceId, Selection, primitives};

        let mesh = primitives::cube(1.0);
        let mut hair = Hair::new(HairSettings {
            count: 4,
            segments: 3,
            length: 0.2,
            width: 0.01,
            curl: 0.2,
            seed: 3,
            color: [60, 40, 30],
            roughness: 0.6,
            ..HairSettings::default()
        });
        hair.grow(&mesh, &Selection::faces([FaceId::new(0)]))
            .expect("grow");
        (mesh, hair)
    }

    #[test]
    fn export_appends_hair_as_a_second_mesh_and_material() {
        let (mesh, hair) = cube_with_hair();
        let bytes = export(&mesh, &hair).expect("export");
        let (json_bytes, bin) = container(&bytes).expect("container");
        let json: Value = serde_json::from_slice(json_bytes).expect("json");
        let bin = bin.expect("bin chunk");
        assert_eq!(json["asset"]["version"], "2.0");
        assert_eq!(json["meshes"].as_array().expect("meshes").len(), 2);
        assert_eq!(json["nodes"].as_array().expect("nodes").len(), 2);
        let primitives = json["meshes"][1]["primitives"]
            .as_array()
            .expect("primitive");
        assert_eq!(primitives.len(), 1);
        let primitive = &primitives[0];
        assert_eq!(primitive["mode"], 4);
        assert!(primitive["attributes"].get("TANGENT").is_none());
        let material_index = primitive["material"].as_u64().expect("material") as usize;
        let material = &json["materials"][material_index];
        assert_eq!(material["name"], HAIR_MATERIAL);
        assert_eq!(material["doubleSided"], true);
        let pbr = &material["pbrMetallicRoughness"];
        assert_eq!(pbr["metallicFactor"], 0.0);
        let roughness = pbr["roughnessFactor"].as_f64().expect("roughness");
        assert!((roughness - 0.6).abs() < 1e-6, "roughness {roughness}");
        let factor = pbr["baseColorFactor"].as_array().expect("color");
        assert_eq!(factor.len(), 4);
        assert_eq!(factor[3], 1.0);
        for (value, channel) in factor.iter().zip([60u8, 40, 30]) {
            let expected = srgb_to_linear(channel) as f64;
            assert!(
                (value.as_f64().expect("channel") - expected).abs() < 1e-6,
                "{value} vs {expected}"
            );
        }

        let position_accessor = primitive["attributes"]["POSITION"].as_u64().expect("pos") as usize;
        let normal_accessor = primitive["attributes"]["NORMAL"].as_u64().expect("normal") as usize;
        let index_accessor = primitive["indices"].as_u64().expect("index") as usize;
        let ribbon = hair.ribbons();
        assert_eq!(
            json["accessors"][position_accessor]["count"],
            ribbon.positions.len()
        );
        assert_eq!(
            json["accessors"][normal_accessor]["count"],
            ribbon.normals.len()
        );
        assert_eq!(
            json["accessors"][index_accessor]["count"],
            ribbon.indices.len()
        );
        assert_eq!(
            json["accessors"][index_accessor]["componentType"],
            UNSIGNED_INT
        );
        let position_view = json["accessors"][position_accessor]["bufferView"]
            .as_u64()
            .expect("view") as usize;
        let view_start = json["bufferViews"][position_view]["byteOffset"]
            .as_u64()
            .expect("offset") as usize;
        let first = &bin[view_start..view_start + 4];
        assert_eq!(
            f32::from_le_bytes([first[0], first[1], first[2], first[3]]),
            ribbon.positions[0][0]
        );
        assert_eq!(json["buffers"][0]["byteLength"], bin.len() as u64);
    }

    #[test]
    fn export_with_paint_embeds_textures_and_uvs() {
        let mesh = crate::mesh::primitives::cube(1.0);
        let mut paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        paint
            .fill(&crate::PaintFillOptions {
                channel: crate::Channel::Base,
                layer: 0,
                color: [12, 180, 60],
                value: 1.0,
                erase: false,
                invert: false,
                uv: None,
            })
            .expect("fill");
        let bytes = export_with_paint(&mesh, &Hair::default(), Some(&paint)).expect("export");
        let (json_bytes, bin) = container(&bytes).expect("container");
        let json: Value = serde_json::from_slice(json_bytes).expect("json");
        let bin = bin.expect("bin chunk");
        assert_eq!(json["images"].as_array().expect("images").len(), 3);
        assert_eq!(json["textures"].as_array().expect("textures").len(), 3);
        assert_eq!(json["samplers"].as_array().expect("samplers").len(), 1);
        let primitive = &json["meshes"][0]["primitives"][0];
        assert!(primitive["attributes"].get("TEXCOORD_0").is_some());
        let uv_accessor = primitive["attributes"]["TEXCOORD_0"].as_u64().expect("uv") as usize;
        assert_eq!(json["accessors"][uv_accessor]["type"], "VEC2");
        assert_eq!(json["accessors"][uv_accessor]["count"], 24);
        let material_index = primitive["material"].as_u64().expect("material") as usize;
        let material = &json["materials"][material_index];
        let pbr = &material["pbrMetallicRoughness"];
        assert!(pbr["baseColorTexture"]["index"].is_u64());
        assert!(pbr["metallicRoughnessTexture"]["index"].is_u64());
        assert!(material["normalTexture"]["index"].is_u64());
        assert!(material.get("occlusionTexture").is_none());
        assert!(material.get("emissiveTexture").is_none());
        assert!(material.get("emissiveFactor").is_none());
        assert_eq!(pbr["metallicFactor"], 1.0);
        assert_eq!(pbr["roughnessFactor"], 1.0);
        for image in json["images"].as_array().expect("images") {
            let view = image["bufferView"].as_u64().expect("view") as usize;
            let offset = json["bufferViews"][view]["byteOffset"]
                .as_u64()
                .expect("offset") as usize;
            let length = json["bufferViews"][view]["byteLength"]
                .as_u64()
                .expect("length") as usize;
            assert_eq!(&bin[offset..offset + 8], b"\x89PNG\r\n\x1a\n");
            assert!(length > 8);
            assert_eq!(image["mimeType"], "image/png");
        }
    }

    #[test]
    fn export_with_paint_writes_orm_and_emissive_maps_when_painted() {
        let mesh = crate::mesh::primitives::cube(1.0);
        let mut paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        for (channel, color, value) in [
            (crate::Channel::Base, [12, 180, 60], 1.0),
            (crate::Channel::Roughness, [0, 0, 0], 0.25),
            (crate::Channel::Metalness, [0, 0, 0], 0.5),
            (crate::Channel::Occlusion, [0, 0, 0], 0.4),
            (crate::Channel::Emissive, [200, 80, 20], 1.0),
        ] {
            paint
                .fill(&crate::PaintFillOptions {
                    channel,
                    layer: 0,
                    color,
                    value,
                    erase: false,
                    invert: false,
                    uv: None,
                })
                .expect("fill");
        }
        let baked = bake::bake_with_paint(&mesh, &Hair::default(), Some(&paint)).expect("bake");
        let maps = baked.paint.expect("maps");
        assert!(maps.occlusion.is_some() && maps.emissive.is_some());
        let bytes = export_with_paint(&mesh, &Hair::default(), Some(&paint)).expect("export");
        let (json_bytes, bin) = container(&bytes).expect("container");
        let json: Value = serde_json::from_slice(json_bytes).expect("json");
        let bin = bin.expect("bin chunk");
        assert_eq!(json["images"].as_array().expect("images").len(), 4);
        assert_eq!(json["textures"].as_array().expect("textures").len(), 4);
        let material = &json["materials"][0];
        let pbr = &material["pbrMetallicRoughness"];
        let mr_texture = pbr["metallicRoughnessTexture"]["index"]
            .as_u64()
            .expect("metallic-roughness texture") as usize;
        let occlusion_texture = material["occlusionTexture"]["index"]
            .as_u64()
            .expect("occlusion texture") as usize;
        assert_eq!(
            occlusion_texture, mr_texture,
            "occlusion shares the ORM texture"
        );
        let emissive_texture = material["emissiveTexture"]["index"]
            .as_u64()
            .expect("emissive texture") as usize;
        assert_ne!(emissive_texture, mr_texture);
        assert_eq!(
            material["emissiveFactor"],
            serde_json::json!([1.0, 1.0, 1.0])
        );
        let decode = |texture: usize| {
            let source = json["textures"][texture]["source"]
                .as_u64()
                .expect("source") as usize;
            let view = json["images"][source]["bufferView"].as_u64().expect("view") as usize;
            let offset = json["bufferViews"][view]["byteOffset"]
                .as_u64()
                .expect("offset") as usize;
            let length = json["bufferViews"][view]["byteLength"]
                .as_u64()
                .expect("length") as usize;
            let (w, h, rgba) =
                paint::decode_png_rgba(&bin[offset..offset + length]).expect("decode");
            assert_eq!((w, h), (64, 64));
            rgba
        };
        let orm = decode(mr_texture);
        assert_eq!(orm, maps.orm_rgba());
        let emissive = decode(emissive_texture);
        assert_eq!(Some(&emissive), maps.emissive.as_ref());
        let covered = paint
            .coverage()
            .iter()
            .position(|value| *value != 0)
            .expect("a covered texel");
        let at = covered * 4;
        assert_eq!(
            &orm[at..at + 4],
            &[102, 64, 128, 255],
            "ORM packs occlusion, roughness and metalness"
        );
        assert_eq!(&emissive[at..at + 4], &[200, 80, 20, 255]);
    }

    #[test]
    fn export_with_paint_occlusion_alone_uses_orm_without_emissive() {
        let mesh = crate::mesh::primitives::cube(1.0);
        let mut paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        fill_paint(&mut paint, crate::Channel::Occlusion, [0, 0, 0], 0.4);
        let maps = bake::bake_with_paint(&mesh, &Hair::default(), Some(&paint))
            .expect("bake")
            .paint
            .expect("maps");
        assert!(maps.occlusion.is_some() && maps.emissive.is_none());
        let bytes = export_with_paint(&mesh, &Hair::default(), Some(&paint)).expect("export");
        let (json_bytes, bin) = container(&bytes).expect("container");
        let json: Value = serde_json::from_slice(json_bytes).expect("json");
        let bin = bin.expect("bin chunk");
        assert_eq!(json["images"].as_array().expect("images").len(), 3);
        assert_eq!(json["textures"].as_array().expect("textures").len(), 3);
        let material = &json["materials"][0];
        let mr_texture = material["pbrMetallicRoughness"]["metallicRoughnessTexture"]["index"]
            .as_u64()
            .expect("metallic-roughness texture") as usize;
        let occlusion_texture = material["occlusionTexture"]["index"]
            .as_u64()
            .expect("occlusion texture") as usize;
        assert_eq!(occlusion_texture, mr_texture);
        assert!(material.get("emissiveTexture").is_none());
        assert!(material.get("emissiveFactor").is_none());
        let orm = texture_pixels(&json, bin, mr_texture);
        assert_eq!(orm, maps.orm_rgba());
        let covered = paint
            .coverage()
            .iter()
            .position(|value| *value != 0)
            .expect("a covered texel");
        let at = covered * 4;
        assert_eq!(orm[at], 102, "ORM red holds occlusion");
        assert_eq!(orm[at + 3], 255);
    }

    #[test]
    fn export_with_paint_emissive_alone_adds_emissive_without_orm() {
        let mesh = crate::mesh::primitives::cube(1.0);
        let mut paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        fill_paint(&mut paint, crate::Channel::Emissive, [200, 80, 20], 1.0);
        let maps = bake::bake_with_paint(&mesh, &Hair::default(), Some(&paint))
            .expect("bake")
            .paint
            .expect("maps");
        assert!(maps.occlusion.is_none() && maps.emissive.is_some());
        let bytes = export_with_paint(&mesh, &Hair::default(), Some(&paint)).expect("export");
        let (json_bytes, bin) = container(&bytes).expect("container");
        let json: Value = serde_json::from_slice(json_bytes).expect("json");
        let bin = bin.expect("bin chunk");
        assert_eq!(json["images"].as_array().expect("images").len(), 4);
        assert_eq!(json["textures"].as_array().expect("textures").len(), 4);
        let material = &json["materials"][0];
        let mr_texture = material["pbrMetallicRoughness"]["metallicRoughnessTexture"]["index"]
            .as_u64()
            .expect("metallic-roughness texture") as usize;
        assert!(material.get("occlusionTexture").is_none());
        let emissive_texture = material["emissiveTexture"]["index"]
            .as_u64()
            .expect("emissive texture") as usize;
        assert_ne!(emissive_texture, mr_texture);
        assert_eq!(
            material["emissiveFactor"],
            serde_json::json!([1.0, 1.0, 1.0])
        );
        assert_eq!(
            texture_pixels(&json, bin, mr_texture),
            maps.metallic_roughness
        );
        assert_eq!(
            texture_pixels(&json, bin, emissive_texture),
            maps.emissive.expect("emissive map")
        );
    }

    #[test]
    fn export_with_paint_writes_gltf_tangents() {
        let mesh = crate::mesh::primitives::cube(1.0);
        let mut paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        paint
            .fill(&crate::PaintFillOptions {
                channel: crate::Channel::Base,
                layer: 0,
                color: [12, 180, 60],
                value: 1.0,
                erase: false,
                invert: false,
                uv: None,
            })
            .expect("fill");
        let bytes = export_with_paint(&mesh, &Hair::default(), Some(&paint)).expect("export");
        let (json_bytes, bin) = container(&bytes).expect("container");
        let json: Value = serde_json::from_slice(json_bytes).expect("json");
        let bin = bin.expect("bin chunk");
        let primitive = &json["meshes"][0]["primitives"][0];
        let tangent_accessor = primitive["attributes"]["TANGENT"]
            .as_u64()
            .expect("tangent attribute") as usize;
        assert_eq!(json["accessors"][tangent_accessor]["type"], "VEC4");
        assert_eq!(json["accessors"][tangent_accessor]["componentType"], FLOAT);
        assert_eq!(json["accessors"][tangent_accessor]["count"], 24);
        let tangent_view = json["accessors"][tangent_accessor]["bufferView"]
            .as_u64()
            .expect("view") as usize;
        let tangent_offset = json["bufferViews"][tangent_view]["byteOffset"]
            .as_u64()
            .expect("offset") as usize;
        let tangent_length = json["bufferViews"][tangent_view]["byteLength"]
            .as_u64()
            .expect("length") as usize;
        assert_eq!(tangent_length, 24 * 16);
        let tangents: Vec<[f32; 4]> = bin[tangent_offset..tangent_offset + tangent_length]
            .as_chunks::<16>()
            .0
            .iter()
            .map(|chunk| {
                let mut value = [0.0f32; 4];
                for (slot, word) in value.iter_mut().zip(chunk.as_chunks::<4>().0) {
                    *slot = f32::from_le_bytes(*word);
                }
                value
            })
            .collect();
        for tangent in &tangents {
            let length =
                (tangent[0] * tangent[0] + tangent[1] * tangent[1] + tangent[2] * tangent[2])
                    .sqrt();
            assert!((length - 1.0).abs() < 1e-4, "tangent length {length}");
            assert!(tangent[3] == 1.0 || tangent[3] == -1.0, "w {}", tangent[3]);
        }

        let read_floats = |attribute: &str, width: usize| -> Vec<Vec<f32>> {
            let accessor = primitive["attributes"][attribute]
                .as_u64()
                .expect("attribute") as usize;
            let view = json["accessors"][accessor]["bufferView"]
                .as_u64()
                .expect("view") as usize;
            let offset = json["bufferViews"][view]["byteOffset"]
                .as_u64()
                .expect("offset") as usize;
            let length = json["bufferViews"][view]["byteLength"]
                .as_u64()
                .expect("length") as usize;
            assert_eq!(length, 24 * width * 4, "{attribute} length");
            bin[offset..offset + length]
                .chunks_exact(width * 4)
                .map(|chunk| {
                    chunk
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|word| f32::from_le_bytes(*word))
                        .collect()
                })
                .collect()
        };
        let positions = read_floats("POSITION", 3);
        let normals = read_floats("NORMAL", 3);
        let uvs = read_floats("TEXCOORD_0", 2);
        let index_accessor = primitive["indices"].as_u64().expect("indices") as usize;
        let index_view = json["accessors"][index_accessor]["bufferView"]
            .as_u64()
            .expect("view") as usize;
        let index_offset = json["bufferViews"][index_view]["byteOffset"]
            .as_u64()
            .expect("offset") as usize;
        let index_length = json["bufferViews"][index_view]["byteLength"]
            .as_u64()
            .expect("length") as usize;
        let indices: Vec<usize> = bin[index_offset..index_offset + index_length]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| u32::from_le_bytes(*chunk) as usize)
            .collect();
        let mut checked = [false; 24];
        for triangle in indices.as_chunks::<3>().0 {
            let [i0, i1, i2] = *triangle;
            let sub = |a: &[f32], b: &[f32]| -> Vec<f32> {
                a.iter().zip(b).map(|(x, y)| x - y).collect()
            };
            let e1 = sub(&positions[i1], &positions[i0]);
            let e2 = sub(&positions[i2], &positions[i0]);
            let duv1 = sub(&uvs[i1], &uvs[i0]);
            let duv2 = sub(&uvs[i2], &uvs[i0]);
            let det = duv1[0] * duv2[1] - duv2[0] * duv1[1];
            if det.abs() < 1e-9 {
                continue;
            }
            let dp_du: Vec<f32> = (0..3)
                .map(|axis| (e1[axis] * duv2[1] - e2[axis] * duv1[1]) / det)
                .collect();
            let dp_dv: Vec<f32> = (0..3)
                .map(|axis| (e2[axis] * duv1[0] - e1[axis] * duv2[0]) / det)
                .collect();
            let up: Vec<f32> = dp_dv.iter().map(|value| -value).collect();
            for index in [i0, i1, i2] {
                let n = &normals[index];
                let t = &tangents[index];
                let dot =
                    |a: &[f32], b: &[f32]| -> f32 { a.iter().zip(b).map(|(x, y)| x * y).sum() };
                assert!(dot(&t[..3], n).abs() < 1e-4, "tangent is not perpendicular");
                assert!(dot(&t[..3], &dp_du) > 0.0, "tangent must point along +U");
                let cross = [
                    n[1] * t[2] - n[2] * t[1],
                    n[2] * t[0] - n[0] * t[2],
                    n[0] * t[1] - n[1] * t[0],
                ];
                let bitangent: Vec<f32> = cross.iter().map(|value| value * t[3]).collect();
                assert!(
                    dot(&bitangent, &up) > 0.0,
                    "bitangent must point along -V (green up)"
                );
                checked[index] = true;
            }
        }
        assert!(checked.iter().all(|seen| *seen), "every vertex is checked");
    }

    #[test]
    fn export_without_hair_has_only_the_mesh() {
        let mesh = crate::mesh::primitives::cube(1.0);
        let bytes = export(&mesh, &Hair::default()).expect("export");
        let (json_bytes, _) = container(&bytes).expect("container");
        let json: Value = serde_json::from_slice(json_bytes).expect("json");
        assert_eq!(json["meshes"].as_array().expect("meshes").len(), 1);
        assert_eq!(json["materials"].as_array().expect("materials").len(), 1);
        assert_eq!(json["materials"][0]["name"], MESH_MATERIAL);
        assert!(json["materials"][0].get("doubleSided").is_none());
        let pbr = &json["materials"][0]["pbrMetallicRoughness"];
        let factor = pbr["baseColorFactor"].as_array().expect("mesh colour");
        for (value, expected) in factor.iter().zip([0.62f32, 0.68, 0.78, 1.0]) {
            assert!(
                (value.as_f64().expect("channel") - expected as f64).abs() < 1e-6,
                "{value} vs {expected}"
            );
        }
        let roughness = pbr["roughnessFactor"].as_f64().expect("roughness");
        assert!((roughness - 0.65).abs() < 1e-6, "roughness {roughness}");
        let primitive = &json["meshes"][0]["primitives"][0];
        assert!(primitive["attributes"].get("TANGENT").is_none());
    }

    #[test]
    fn compute_tangents_falls_back_for_degenerate_uvs() {
        let tri = TriMesh {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.5, 0.5]; 3],
            indices: vec![0, 1, 2],
        };
        let tangents = compute_tangents(&tri);
        assert_eq!(tangents.len(), 3);
        for tangent in tangents {
            let length =
                (tangent[0] * tangent[0] + tangent[1] * tangent[1] + tangent[2] * tangent[2])
                    .sqrt();
            assert!((length - 1.0).abs() < 1e-4, "tangent length {length}");
            assert!(tangent[3] == 1.0 || tangent[3] == -1.0, "w {}", tangent[3]);
            assert!(
                tangent[2].abs() < 1e-4,
                "tangent must stay perpendicular to +Z"
            );
        }
    }

    #[test]
    fn export_refuses_zero_area_hair_ribbons() {
        use crate::hair::{Guide, HairSettings};

        let mesh = crate::mesh::primitives::cube(1.0);
        let mut hair = Hair::new(HairSettings {
            segments: 3,
            ..HairSettings::default()
        });
        hair.guides_mut().push(Guide {
            points: vec![Vec3::ZERO, Vec3::Y, Vec3::Y, Vec3::Y * 2.0],
            root_normal: Vec3::Y,
        });
        let error = export(&mesh, &hair).expect_err("zero-area ribbons");
        assert!(error.contains("hair ribbon triangle"), "{error}");
        assert!(error.contains("zero"), "{error}");
    }

    #[test]
    fn export_refuses_incomplete_hair_guides() {
        let (mesh, mut hair) = cube_with_hair();
        use crate::hair::Guide;
        hair.guides_mut().push(Guide {
            points: vec![Vec3::Y],
            root_normal: Vec3::Y,
        });
        let error = export(&mesh, &hair).expect_err("one-point guide");
        assert!(error.contains("at least 2 points"), "{error}");
    }

    fn concave_l_mesh() -> Mesh {
        Mesh::from_polygons(
            vec![
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(2.0, 1.0, 0.0),
                Vec3::new(1.0, 1.0, 0.0),
                Vec3::new(1.0, 2.0, 0.0),
                Vec3::new(0.0, 2.0, 0.0),
                Vec3::new(0.0, 0.0, 0.0),
            ],
            vec![vec![0, 1, 2, 3, 4, 5]],
        )
        .expect("L face")
    }

    #[test]
    fn export_ear_clips_concave_faces_with_flat_normals() {
        let mesh = concave_l_mesh();
        let bytes = export(&mesh, &Hair::default()).expect("export");
        let (json_bytes, bin) = container(&bytes).expect("container");
        let gltf: Gltf = serde_json::from_slice(json_bytes).expect("gltf");
        let bin = bin.expect("bin chunk");
        let primitive = &gltf.meshes[0].primitives[0];
        let positions = read_vec3(bin, &gltf, primitive.attributes["POSITION"]).expect("positions");
        let normals = read_vec3(bin, &gltf, primitive.attributes["NORMAL"]).expect("normals");
        let indices =
            read_scalar(bin, &gltf, primitive.indices.expect("indices")).expect("indices");
        assert_eq!(positions.len(), 6);
        assert_eq!(normals.len(), 6);
        assert_eq!(indices.len(), 12);
        assert!(normals.iter().all(|n| n.distance(Vec3::Z) < 1e-6));
        assert!(
            indices
                .iter()
                .all(|index| (*index as usize) < positions.len())
        );
        let mut area = 0.0;
        for triangle in indices.as_chunks::<3>().0 {
            let corner = |slot: u32| positions[slot as usize];
            let cross = (corner(triangle[1]) - corner(triangle[0]))
                .cross(corner(triangle[2]) - corner(triangle[0]));
            assert!(cross.z > 0.0, "triangle flipped: {cross:?}");
            area += cross.length() * 0.5;
        }
        assert!((area - 3.0).abs() < 1e-5, "area {area}");

        let imported = import(&bytes).expect("import exported L face");
        assert_eq!(imported.triangle_count(), 4);
        assert_eq!(imported.face_count(), 4);
        assert!(validate::check(&imported).is_ok());
    }

    #[test]
    fn export_refuses_non_finite_and_untriangulable_mesh_faces() {
        let mut mesh = crate::mesh::primitives::cube(1.0);
        mesh.set_position(crate::mesh::VertId::new(0), Vec3::new(f32::NAN, 0.0, 0.0));
        let error = export(&mesh, &Hair::default()).expect_err("non-finite vertex");
        assert!(error.contains("not finite"), "{error}");

        let flat = Mesh::from_polygons(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(3.0, 0.0, 0.0),
            ],
            vec![vec![0, 1, 2, 3]],
        )
        .expect("collinear face mesh");
        let error = export(&flat, &Hair::default()).expect_err("zero-area face");
        assert!(error.contains("face 0"), "{error}");
        assert!(error.contains("cannot be triangulated"), "{error}");
    }

    #[test]
    fn export_hair_alone_writes_the_hair_mesh() {
        use crate::hair::{Guide, HairSettings};

        let mut hair = Hair::new(HairSettings {
            segments: 2,
            ..HairSettings::default()
        });
        hair.guides_mut().push(Guide {
            points: vec![Vec3::ZERO, Vec3::Y, Vec3::Y * 2.0],
            root_normal: Vec3::Y,
        });
        let bytes = export(&Mesh::default(), &hair).expect("hair-only export");
        let (json_bytes, bin) = container(&bytes).expect("container");
        let json: Value = serde_json::from_slice(json_bytes).expect("json");
        let gltf: Gltf = serde_json::from_slice(json_bytes).expect("gltf");
        let bin = bin.expect("bin chunk");
        assert_eq!(json["meshes"].as_array().expect("meshes").len(), 1);
        assert_eq!(json["nodes"][0]["name"], "Hair");
        assert_eq!(json["materials"].as_array().expect("materials").len(), 1);
        assert_eq!(json["materials"][0]["name"], HAIR_MATERIAL);
        assert_eq!(json["materials"][0]["doubleSided"], true);
        let primitive = &gltf.meshes[0].primitives[0];
        let ribbon = hair.ribbons();
        let positions = read_vec3(bin, &gltf, primitive.attributes["POSITION"]).expect("positions");
        let indices =
            read_scalar(bin, &gltf, primitive.indices.expect("indices")).expect("indices");
        assert_eq!(positions.len(), ribbon.positions.len());
        assert_eq!(indices.len(), ribbon.indices.len());
        assert!(positions.iter().all(|point| point.is_finite()));
    }

    #[test]
    fn exported_mesh_only_glb_imports_back() {
        let mesh = crate::mesh::primitives::cube(1.0);
        let bytes = export(&mesh, &Hair::default()).expect("export");
        let imported = import(&bytes).expect("import exported mesh");
        assert_eq!(imported.triangle_count(), mesh.triangle_count());
        assert_eq!(imported.face_count(), mesh.triangle_count());
        assert!(validate::check(&imported).is_ok());
    }

    #[test]
    fn export_file_writes_bytes_and_empty_export_is_refused() {
        let (mesh, hair) = cube_with_hair();
        let path = std::env::temp_dir().join(format!("simp-glb-{}.glb", std::process::id()));
        export_file(&path, &mesh, &hair).expect("write");
        let bytes = std::fs::read(&path).expect("read");
        assert_eq!(&bytes[..4], b"glTF");
        let _ = std::fs::remove_file(&path);
        assert!(export(&Mesh::default(), &Hair::default()).is_err());
    }
}
