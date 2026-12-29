//! OBJ + MTL export: mesh triangles first, then hair ribbons as triangles with
//! their own material.

use std::path::Path;

use crate::bake;
use crate::hair::Hair;
use crate::material::{MESH_BASE_COLOR, MESH_ROUGHNESS, linear_to_srgb};
use crate::mesh::Mesh;
use crate::paint::{self, Paint};
use crate::tri::TriMesh;

/// Material name for the mesh geometry.
pub const MESH_MATERIAL: &str = "Mesh";
/// Material name for the hair ribbons.
pub const HAIR_MATERIAL: &str = "Hair";

/// The two text files of one OBJ export.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjExport {
    pub obj: String,
    pub mtl: String,
    /// PNG textures referenced by the MTL, as `(file name, bytes)`.
    pub textures: Vec<(String, Vec<u8>)>,
}

/// Format the mesh triangles and hair ribbons as OBJ plus MTL text.
pub fn export(mesh: &Mesh, hair: &Hair) -> Result<ObjExport, String> {
    export_with_paint(mesh, hair, None)
}

/// Format the mesh, hair and optional paint maps as OBJ plus MTL text.
///
/// Painted meshes write `map_Kd`, `norm`, `map_Pr` and `map_Pm`; a painted
/// emissive channel also adds `map_Ke` and an emissive PNG. Occlusion has no
/// standard OBJ material map, so it is exported in GLB only.
pub fn export_with_paint(
    mesh: &Mesh,
    hair: &Hair,
    paint: Option<&Paint>,
) -> Result<ObjExport, String> {
    export_with_paint_at(mesh, hair, paint, None)
}

/// Format the mesh, hair and optional paint maps at an optional Vector bake side.
pub fn export_with_paint_at(
    mesh: &Mesh,
    hair: &Hair,
    paint: Option<&Paint>,
    bake_resolution: Option<u32>,
) -> Result<ObjExport, String> {
    let baked = bake::bake_with_paint_at(mesh, hair, paint, bake_resolution)
        .map_err(|problem| format!("cannot export OBJ: {problem}"))?;
    let mesh_tri = baked.mesh;
    let hair_tri = baked.hair;
    if mesh_tri.is_empty() && hair_tri.is_empty() {
        return Err("nothing to export: the mesh and hair are empty".into());
    }

    let mut obj = String::new();
    obj.push_str("# SIMP OBJ export\n");
    obj.push_str("mtllib model.mtl\n");
    let mut next_vertex = 1usize;
    if !mesh_tri.is_empty() {
        obj.push_str("o Mesh\n");
        let base = next_vertex;
        append_geometry(&mut obj, &mesh_tri, &mut next_vertex, true);
        obj.push_str(&format!("usemtl {MESH_MATERIAL}\n"));
        append_faces(&mut obj, &mesh_tri, base, true);
    }
    if !hair_tri.is_empty() {
        obj.push_str("o Hair\n");
        let base = next_vertex;
        append_geometry(&mut obj, &hair_tri, &mut next_vertex, false);
        obj.push_str(&format!("usemtl {HAIR_MATERIAL}\n"));
        append_faces(&mut obj, &hair_tri, base, false);
    }

    let mut mtl = String::new();
    mtl.push_str("# SIMP MTL export\n");
    let mesh_srgb = [
        linear_to_srgb(MESH_BASE_COLOR[0]),
        linear_to_srgb(MESH_BASE_COLOR[1]),
        linear_to_srgb(MESH_BASE_COLOR[2]),
    ];
    if !mesh_tri.is_empty() {
        mtl.push_str(&format!("newmtl {MESH_MATERIAL}\n"));
        mtl.push_str(&format!(
            "Kd {:.4} {:.4} {:.4}\n",
            mesh_srgb[0], mesh_srgb[1], mesh_srgb[2]
        ));
        mtl.push_str("Ka 0.0000 0.0000 0.0000\n");
        mtl.push_str("Ks 0.2000 0.2000 0.2000\n");
        mtl.push_str(&format!("Ns {:.4}\n", ns_from_roughness(MESH_ROUGHNESS)));
        mtl.push_str(&format!("Pr {MESH_ROUGHNESS:.4}\n"));
        mtl.push_str("d 1.0000\n");
        mtl.push_str("illum 2\n");
        if let Some(maps) = &baked.paint {
            mtl.push_str("map_Kd model_base_color.png\n");
            mtl.push_str("norm model_normal.png\n");
            mtl.push_str("map_Pr model_roughness.png\n");
            mtl.push_str("map_Pm model_metalness.png\n");
            if maps.emissive.is_some() {
                mtl.push_str("map_Ke model_emissive.png\n");
            }
        }
        mtl.push('\n');
    }
    if !hair_tri.is_empty() {
        let settings = hair.settings();
        let color = settings.color;
        mtl.push_str(&format!("newmtl {HAIR_MATERIAL}\n"));
        mtl.push_str(&format!(
            "Kd {:.4} {:.4} {:.4}\n",
            color[0] as f32 / 255.0,
            color[1] as f32 / 255.0,
            color[2] as f32 / 255.0
        ));
        mtl.push_str("Ka 0.0000 0.0000 0.0000\n");
        mtl.push_str("Ks 0.2000 0.2000 0.2000\n");
        mtl.push_str(&format!(
            "Ns {:.4}\n",
            ns_from_roughness(settings.roughness)
        ));
        mtl.push_str(&format!("Pr {:.4}\n", settings.roughness));
        mtl.push_str("d 1.0000\n");
        mtl.push_str("illum 2\n");
        mtl.push_str("# double-sided hair ribbons\n\n");
    }

    let mut textures = Vec::new();
    if let Some(maps) = &baked.paint {
        let res = maps.resolution;
        let roughness = grayscale_channel(&maps.metallic_roughness, 1);
        let metalness = grayscale_channel(&maps.metallic_roughness, 2);
        textures.push((
            "model_base_color.png".to_string(),
            paint::encode_png_rgba(res, res, &maps.base)?,
        ));
        textures.push((
            "model_normal.png".to_string(),
            paint::encode_png_rgba(res, res, &maps.normal)?,
        ));
        textures.push((
            "model_roughness.png".to_string(),
            paint::encode_png_rgba(res, res, &roughness)?,
        ));
        textures.push((
            "model_metalness.png".to_string(),
            paint::encode_png_rgba(res, res, &metalness)?,
        ));
        if let Some(emissive) = &maps.emissive {
            textures.push((
                "model_emissive.png".to_string(),
                paint::encode_png_rgba(res, res, emissive)?,
            ));
        }
    }
    Ok(ObjExport { obj, mtl, textures })
}

fn grayscale_channel(rgba: &[u8], channel: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgba.len());
    for pixel in rgba.as_chunks::<4>().0 {
        let value = pixel[channel];
        out.extend_from_slice(&[value, value, value, 255]);
    }
    out
}

fn ns_from_roughness(roughness: f32) -> f32 {
    10.0 + (1.0 - roughness).powf(2.0) * 890.0
}

fn append_geometry(obj: &mut String, tri: &TriMesh, next_vertex: &mut usize, with_uv: bool) {
    for position in &tri.positions {
        obj.push_str(&format!(
            "v {:.6} {:.6} {:.6}\n",
            position[0], position[1], position[2]
        ));
    }
    if with_uv && tri.uvs.len() == tri.positions.len() && !tri.uvs.is_empty() {
        for uv in &tri.uvs {
            obj.push_str(&format!("vt {:.6} {:.6}\n", uv[0], 1.0 - uv[1]));
        }
    }
    for normal in &tri.normals {
        obj.push_str(&format!(
            "vn {:.6} {:.6} {:.6}\n",
            normal[0], normal[1], normal[2]
        ));
    }
    *next_vertex += tri.positions.len();
}

fn append_faces(obj: &mut String, tri: &TriMesh, base: usize, with_uv: bool) {
    let has_uv = with_uv && tri.uvs.len() == tri.positions.len() && !tri.uvs.is_empty();
    for chunk in tri.indices.as_chunks::<3>().0 {
        let a = chunk[0] as usize + base;
        let b = chunk[1] as usize + base;
        let c = chunk[2] as usize + base;
        if has_uv {
            obj.push_str(&format!("f {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}\n"));
        } else {
            obj.push_str(&format!("f {a}//{a} {b}//{b} {c}//{c}\n"));
        }
    }
}

/// Write an OBJ file and its sibling MTL file. Returns the written file
/// names in order: OBJ, MTL.
pub fn write(path: &Path, mesh: &Mesh, hair: &Hair) -> Result<Vec<String>, String> {
    write_with_paint(path, mesh, hair, None)
}

/// Write an OBJ, its MTL and any paint PNGs next to the OBJ. Returns the
/// written file names in order: OBJ, MTL, then each paint PNG.
pub fn write_with_paint(
    path: &Path,
    mesh: &Mesh,
    hair: &Hair,
    paint: Option<&Paint>,
) -> Result<Vec<String>, String> {
    write_with_paint_at(path, mesh, hair, paint, None)
}

/// Write an OBJ, MTL and any paint PNGs at an optional Vector bake side.
pub fn write_with_paint_at(
    path: &Path,
    mesh: &Mesh,
    hair: &Hair,
    paint: Option<&Paint>,
    bake_resolution: Option<u32>,
) -> Result<Vec<String>, String> {
    let files = export_with_paint_at(mesh, hair, paint, bake_resolution)?;
    let obj_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("bad export path: {}", path.display()))?
        .to_string();
    let mtl_path = path.with_extension("mtl");
    let mtl_name = mtl_path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("bad material path: {}", mtl_path.display()))?
        .to_string();
    let obj = files
        .obj
        .replacen("mtllib model.mtl", &format!("mtllib {mtl_name}"), 1);
    let stem = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("model");
    let stem: String = stem
        .chars()
        .map(|ch| if ch.is_whitespace() { '_' } else { ch })
        .collect();
    let prefix = format!("{stem}_");
    let mtl = files.mtl.replace("model_", &prefix);
    std::fs::write(path, obj)
        .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    std::fs::write(&mtl_path, mtl)
        .map_err(|error| format!("cannot write {}: {error}", mtl_path.display()))?;
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut written = vec![obj_name, mtl_name];
    for (name, bytes) in files.textures {
        let name = name.replacen("model_", &prefix, 1);
        let texture_path = dir.join(&name);
        std::fs::write(&texture_path, bytes)
            .map_err(|error| format!("cannot write {}: {error}", texture_path.display()))?;
        written.push(name);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hair::HairSettings;
    use crate::mesh::{FaceId, Selection, primitives};
    use glam::Vec3;

    fn cube_with_hair() -> (Mesh, Hair) {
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

    fn count_lines(text: &str, prefix: &str) -> usize {
        text.lines().filter(|line| line.starts_with(prefix)).count()
    }

    #[test]
    fn obj_has_mesh_and_hair_triangles_and_materials() {
        let (mesh, hair) = cube_with_hair();
        let files = export(&mesh, &hair).expect("export");
        let mesh_tri = mesh.try_to_triangles().expect("ear clipping");
        let hair_tri = hair.ribbons();
        assert_eq!(
            count_lines(&files.obj, "f "),
            mesh_tri.triangle_count() + hair_tri.triangle_count()
        );
        assert_eq!(
            count_lines(&files.obj, "v "),
            mesh_tri.positions.len() + hair_tri.positions.len()
        );
        assert_eq!(
            count_lines(&files.obj, "vn "),
            mesh_tri.normals.len() + hair_tri.normals.len()
        );
        assert!(files.obj.contains("usemtl Mesh\n"));
        assert!(files.obj.contains("usemtl Hair\n"));
        assert!(files.obj.contains("o Hair\n"));
        assert!(files.mtl.contains("newmtl Mesh\n"));
        assert!(files.mtl.contains("newmtl Hair\n"));
        assert!(files.mtl.contains("Kd 0.2353 0.1569 0.1176\n"));
        assert!(files.mtl.contains("Pr 0.6000\n"));
        assert!(files.mtl.contains("double-sided"));
    }

    #[test]
    fn obj_without_hair_has_only_the_mesh_material() {
        let mesh = primitives::cube(1.0);
        let files = export(&mesh, &Hair::default()).expect("export");
        assert!(!files.obj.contains("Hair"));
        assert!(!files.mtl.contains("newmtl Hair"));
        assert_eq!(count_lines(&files.obj, "f "), mesh.triangle_count());
    }

    #[test]
    fn obj_export_refuses_incomplete_hair_guides() {
        let (mesh, mut hair) = cube_with_hair();
        use crate::hair::Guide;
        hair.guides_mut().push(Guide {
            points: vec![Vec3::Y],
            root_normal: Vec3::Y,
        });
        let error = export(&mesh, &hair).expect_err("one-point guide");
        assert!(error.contains("at least 2 points"), "{error}");
    }

    #[test]
    fn obj_export_writes_the_mtl_file_next_to_the_obj() {
        let (mesh, hair) = cube_with_hair();
        let dir = std::env::temp_dir().join(format!("simp-obj-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("part.obj");
        let written = write(&path, &mesh, &hair).expect("write");
        assert_eq!(
            written,
            vec!["part.obj".to_string(), "part.mtl".to_string()]
        );
        let obj = std::fs::read_to_string(&path).expect("obj exists");
        let mtl = std::fs::read_to_string(dir.join("part.mtl")).expect("mtl exists");
        assert!(obj.contains("mtllib part.mtl\n"));
        assert!(mtl.contains("newmtl Hair\n"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_export_is_refused() {
        assert!(export(&Mesh::default(), &Hair::default()).is_err());
    }

    #[test]
    fn obj_paint_textures_use_the_baked_maps() {
        let mesh = primitives::cube(1.0);
        let mut paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        for (channel, value) in [
            (paint::Channel::Roughness, 0.25),
            (paint::Channel::Metalness, 0.75),
        ] {
            paint
                .fill(&paint::PaintFillOptions {
                    channel,
                    layer: 0,
                    color: [0, 0, 0],
                    value,
                    erase: false,
                    invert: false,
                    uv: None,
                })
                .expect("fill");
        }
        let files = export_with_paint(&mesh, &Hair::default(), Some(&paint)).expect("export");
        let baked = bake::bake_with_paint(&mesh, &Hair::default(), Some(&paint)).expect("bake");
        let maps = baked.paint.expect("maps");
        let texture = |name: &str| {
            files
                .textures
                .iter()
                .find(|(entry, _)| entry == name)
                .expect(name)
                .1
                .clone()
        };
        let decode = |name: &str| {
            let (w, h, rgba) = paint::decode_png_rgba(&texture(name)).expect("decode");
            assert_eq!((w, h), (64, 64));
            rgba
        };
        assert_eq!(decode("model_base_color.png"), maps.base);
        assert_eq!(decode("model_normal.png"), maps.normal);
        assert!(maps.occlusion.is_none() && maps.emissive.is_none());
        assert!(!files.mtl.contains("map_Ke"));
        assert!(
            !files
                .textures
                .iter()
                .any(|(name, _)| name == "model_emissive.png")
        );
        let rough = decode("model_roughness.png");
        let metal = decode("model_metalness.png");
        let covered = paint
            .coverage()
            .iter()
            .position(|value| *value != 0)
            .expect("a covered texel");
        assert_eq!(rough[covered * 4], 64, "roughness 0.25 rounds to 64");
        assert_eq!(metal[covered * 4], 191, "metalness 0.75 rounds to 191");
        for (index, pixel) in maps
            .metallic_roughness
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
        {
            let at = index * 4;
            assert_eq!(&rough[at..at + 4], &[pixel[1], pixel[1], pixel[1], 255]);
            assert_eq!(&metal[at..at + 4], &[pixel[2], pixel[2], pixel[2], 255]);
        }
    }

    #[test]
    fn obj_paint_exports_emissive_and_keeps_occlusion_glb_only() {
        let mesh = primitives::cube(1.0);
        let mut paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        for (channel, color, value) in [
            (paint::Channel::Occlusion, [0, 0, 0], 0.25),
            (paint::Channel::Emissive, [90, 180, 240], 1.0),
        ] {
            paint
                .fill(&paint::PaintFillOptions {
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
        let files = export_with_paint(&mesh, &Hair::default(), Some(&paint)).expect("export");
        let baked = bake::bake_with_paint(&mesh, &Hair::default(), Some(&paint)).expect("bake");
        let maps = baked.paint.expect("maps");
        assert!(maps.occlusion.is_some());
        assert!(files.mtl.contains("map_Ke model_emissive.png\n"));
        assert!(!files.mtl.contains("map_Ka"));
        assert!(
            !files
                .textures
                .iter()
                .any(|(name, _)| name == "model_occlusion.png" || name == "model_orm.png")
        );
        let png = files
            .textures
            .iter()
            .find(|(name, _)| name == "model_emissive.png")
            .expect("emissive texture")
            .1
            .clone();
        let (w, h, rgba) = paint::decode_png_rgba(&png).expect("decode");
        assert_eq!((w, h), (64, 64));
        assert_eq!(Some(&rgba), maps.emissive.as_ref());

        let dir = std::env::temp_dir().join(format!("simp-obj-glow-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("glow.obj");
        let written =
            write_with_paint(&path, &mesh, &Hair::default(), Some(&paint)).expect("write");
        assert_eq!(
            written,
            [
                "glow.obj",
                "glow.mtl",
                "glow_base_color.png",
                "glow_normal.png",
                "glow_roughness.png",
                "glow_metalness.png",
                "glow_emissive.png"
            ]
            .map(String::from)
        );
        for name in &written {
            assert!(dir.join(name).is_file(), "missing written file {name}");
        }
        let mtl = std::fs::read_to_string(dir.join("glow.mtl")).expect("mtl exists");
        assert!(mtl.contains("map_Ke glow_emissive.png\n"));
        assert!(dir.join("glow_emissive.png").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
