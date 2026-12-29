//! Imposter card bake: rasterize mesh triangles and hair ribbons into an atlas
//! of orthographic view cells, with unlit albedo and normal/depth maps.
//!
//! The bake includes the hair layer as double-sided silhouette ribbons, so the
//! card shows the hair with the mesh. The output folder holds `albedo.png`,
//! `normal_depth.png`, `impostor.json`, both card shaders (`impostor.wgsl` and
//! `impostor.wesl`), a `README.md` and a runnable Bevy 0.20 example crate in
//! `bevy_impostor/`. The card shaders relight the unlit albedo with the baked
//! normal and the scene light.

use std::path::Path;

use glam::Vec3;
use serde::Serialize;
use serde_json::{Value, json};

use crate::bake;
use crate::hair::Hair;
use crate::material::{MESH_BASE_COLOR, linear_to_srgb};
use crate::mesh::Mesh;

/// Default azimuth views across the card.
pub const DEFAULT_AZIMUTH_VIEWS: usize = 8;
/// Default elevation views up the card.
pub const DEFAULT_ELEVATION_VIEWS: usize = 4;
/// Default cell size in pixels.
pub const DEFAULT_CELL: usize = 256;
/// Smallest cell size in pixels.
pub const MIN_CELL: usize = 128;
/// Largest cell size in pixels.
pub const MAX_CELL: usize = 512;
/// Largest atlas side in pixels.
pub const MAX_ATLAS: usize = 4096;
/// Fixed gutter in pixels inside every cell, so bilinear sampling and mipmaps
/// do not pull pixels from a neighbouring cell.
pub const CARD_GUTTER_PX: f32 = 4.0;
/// Largest parallax shift in cell units.
pub const PARALLAX_MAX: f32 = 0.18;
/// Alpha above this value is solid; below it is cut.
pub const ALPHA_CUTOFF: f32 = 0.5;
/// Default ambient light term used by the card shader, the mesh reference
/// renderer and the Bevy example.
pub const CARD_AMBIENT: f32 = 0.35;
/// Default diffuse light term.
pub const CARD_DIFFUSE: f32 = 0.65;
/// Default specular light term.
pub const CARD_SPECULAR: f32 = 0.14;
/// Default specular exponent.
pub const CARD_SHININESS: f32 = 8.0;

/// Default direction to the light, shared by the card shader, `simp check
/// --card` and the Bevy example.
pub const CARD_LIGHT: Vec3 = Vec3::new(0.35, 0.75, 0.55);

/// Plain WGSL card shader, written to `impostor.wgsl` and drawn by SIMP's own
/// preview and check renders.
pub const IMPOSTOR_WGSL: &str = include_str!("../assets/impostor.wgsl");
/// Bevy 0.20 WESL card shader, written to `impostor.wesl`.
pub const IMPOSTOR_WESL: &str = include_str!("../assets/impostor.wesl");
/// Card folder README, written to `README.md`.
pub const IMPOSTOR_README: &str = include_str!("../assets/impostor/README.md");
/// Bevy example `Cargo.toml` template.
pub const BEVY_IMPOSTOR_CARGO: &str = include_str!("../assets/bevy_impostor/Cargo.toml");
/// Bevy example `src/main.rs` template. `@NAME@` tokens are replaced from the
/// bake descriptor.
pub const BEVY_IMPOSTOR_MAIN: &str = include_str!("../assets/bevy_impostor/src/main.rs");
/// Primary shader names accepted by [`CardBake::write_dir_with_shader`].
pub const SHADERS: [&str; 2] = ["bevy", "wgsl"];
/// Files [`CardBake::write_dir_with_shader`] writes, relative to the folder.
pub const CARD_OUTPUT_FILES: &[&str] = &[
    "albedo.png",
    "normal_depth.png",
    "impostor.json",
    "impostor.wgsl",
    "impostor.wesl",
    "README.md",
    "bevy_impostor/Cargo.toml",
    "bevy_impostor/src/main.rs",
    "bevy_impostor/assets/impostor/albedo.png",
    "bevy_impostor/assets/impostor/normal_depth.png",
    "bevy_impostor/assets/impostor/impostor.wesl",
];

/// Which directions the card covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coverage {
    /// Upper hemisphere only.
    Hemi,
    /// Full sphere.
    Full,
}

impl Coverage {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "hemi" => Some(Self::Hemi),
            "full" => Some(Self::Full),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Hemi => "hemi",
            Self::Full => "full",
        }
    }
}

/// Settings for one imposter card bake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardSettings {
    pub azimuth_views: usize,
    pub elevation_views: usize,
    pub cell: usize,
    pub coverage: Coverage,
}

impl Default for CardSettings {
    fn default() -> Self {
        Self {
            azimuth_views: DEFAULT_AZIMUTH_VIEWS,
            elevation_views: DEFAULT_ELEVATION_VIEWS,
            cell: DEFAULT_CELL,
            coverage: Coverage::Hemi,
        }
    }
}

impl CardSettings {
    /// Quick card preset: one view, one cell, blend and parallax off.
    pub fn quick() -> Self {
        Self {
            azimuth_views: 1,
            elevation_views: 1,
            cell: DEFAULT_CELL,
            coverage: Coverage::Hemi,
        }
    }

    /// Full card preset: the default 8 x 4 hemisphere grid.
    pub fn full() -> Self {
        Self::default()
    }

    /// True for the one-view quick card.
    pub fn is_quick(&self) -> bool {
        self.azimuth_views == 1 && self.elevation_views == 1
    }

    /// Parse views written as `AX x EL`, for example `8x4`.
    pub fn parse_views(text: &str) -> Result<(usize, usize), String> {
        let (azimuth, elevation) = text
            .split_once('x')
            .ok_or_else(|| format!("views must be AXxEL, got {text:?}"))?;
        let azimuth = azimuth
            .parse::<usize>()
            .map_err(|_| format!("views must be AXxEL, got {text:?}"))?;
        let elevation = elevation
            .parse::<usize>()
            .map_err(|_| format!("views must be AXxEL, got {text:?}"))?;
        Ok((azimuth, elevation))
    }

    /// Check the view grid and cell size, including the atlas size cap. A
    /// quick card is one view and one elevation; every other card uses 4..=16
    /// azimuth and 2..=8 elevation views.
    pub fn validate(&self) -> Result<(), String> {
        if !self.is_quick() {
            if !(4..=16).contains(&self.azimuth_views) {
                return Err(format!(
                    "azimuth views must be between 4 and 16, got {} (or 1x1 for a quick card)",
                    self.azimuth_views
                ));
            }
            if !(2..=8).contains(&self.elevation_views) {
                return Err(format!(
                    "elevation views must be between 2 and 8, got {} (or 1x1 for a quick card)",
                    self.elevation_views
                ));
            }
        }
        if !(MIN_CELL..=MAX_CELL).contains(&self.cell) {
            return Err(format!(
                "cell size must be between {MIN_CELL} and {MAX_CELL}, got {}",
                self.cell
            ));
        }
        let width = self.azimuth_views * self.cell;
        let height = self.elevation_views * self.cell;
        if width > MAX_ATLAS || height > MAX_ATLAS {
            return Err(format!(
                "atlas {} x {} is larger than {MAX_ATLAS} on a side",
                width, height
            ));
        }
        Ok(())
    }

    pub fn width(&self) -> usize {
        self.azimuth_views * self.cell
    }

    pub fn height(&self) -> usize {
        self.elevation_views * self.cell
    }
}

/// One view cell in the card atlas.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CardCell {
    pub index: usize,
    pub column: usize,
    pub row: usize,
    pub azimuth_deg: f32,
    pub elevation_deg: f32,
    pub direction: [f32; 3],
    /// Pixels with alpha > 0 in this cell.
    pub coverage: usize,
}

/// One baked card atlas and its descriptor.
#[derive(Clone, Debug, PartialEq)]
pub struct CardBake {
    pub width: usize,
    pub height: usize,
    pub cell: usize,
    pub azimuth_views: usize,
    pub elevation_views: usize,
    pub coverage: &'static str,
    pub center: [f32; 3],
    pub radius: f32,
    pub mesh_triangles: usize,
    pub hair_triangles: usize,
    pub triangles: usize,
    pub albedo: Vec<u8>,
    pub normal_depth: Vec<u8>,
    pub cells: Vec<CardCell>,
}

impl CardBake {
    pub fn cell_coverage(&self, cell: usize) -> usize {
        self.cells.get(cell).map(|cell| cell.coverage).unwrap_or(0)
    }

    pub fn total_coverage(&self) -> usize {
        self.cells.iter().map(|cell| cell.coverage).sum()
    }

    /// Shader and blend flags for the shader uniforms: bit 0 = cell blend,
    /// bit 1 = parallax, bit 2 = full-sphere coverage.
    pub fn flags(&self) -> u32 {
        if self.preset_name() == "quick" {
            0
        } else {
            1 | 2 | if self.coverage == "full" { 4 } else { 0 }
        }
    }

    /// `quick` for the one-cell card, otherwise `full`.
    pub fn preset_name(&self) -> &'static str {
        if self.azimuth_views == 1 && self.elevation_views == 1 {
            "quick"
        } else {
            "full"
        }
    }

    /// Descriptor JSON for `impostor.json`, with `bevy` as the primary shader.
    pub fn descriptor(&self) -> Value {
        self.descriptor_with_shader("bevy")
    }

    /// Descriptor JSON for `impostor.json` with the primary shader name
    /// (`bevy` or `wgsl`). Both shader files always ship.
    pub fn descriptor_with_shader(&self, primary: &str) -> Value {
        let primary = if SHADERS.contains(&primary) {
            primary
        } else {
            "bevy"
        };
        json!({
            "version": 2,
            "coverage": self.coverage,
            "preset": self.preset_name(),
            "views": {
                "azimuth": self.azimuth_views,
                "elevation": self.elevation_views,
            },
            "views_x": self.azimuth_views,
            "views_y": self.elevation_views,
            "cell": self.cell,
            "atlas_size": [self.width, self.height],
            "width": self.width,
            "height": self.height,
            "center": self.center,
            "radius": self.radius,
            "albedo": "albedo.png",
            "normal_depth": "normal_depth.png",
            "shaders": {
                "bevy": "impostor.wesl",
                "wgsl": "impostor.wgsl",
                "primary": primary,
            },
            "example": "bevy_impostor",
            "gutter_px": CARD_GUTTER_PX,
            "parallax_max": PARALLAX_MAX,
            "alpha_cutoff": ALPHA_CUTOFF,
            "flags": self.flags(),
            "shade": {
                "ambient": CARD_AMBIENT,
                "diffuse": CARD_DIFFUSE,
                "specular": CARD_SPECULAR,
                "shininess": CARD_SHININESS,
                "light": CARD_LIGHT.normalize().to_array(),
            },
            "mesh_triangles": self.mesh_triangles,
            "hair_triangles": self.hair_triangles,
            "triangles": self.triangles,
            "cells": self.cells,
        })
    }

    /// Write the card folder into `dir`: both atlases, `impostor.json`, both
    /// shaders, the README and the runnable `bevy_impostor/` example crate.
    pub fn write_dir(&self, dir: &Path) -> Result<(), String> {
        self.write_dir_with_shader(dir, "bevy")
    }

    /// Write the card folder with `primary` recorded as the primary shader
    /// (`bevy` or `wgsl`). Both shader files always ship.
    pub fn write_dir_with_shader(&self, dir: &Path, primary: &str) -> Result<(), String> {
        if !SHADERS.contains(&primary) {
            return Err(format!("unknown card shader: {primary} (use bevy or wgsl)"));
        }
        std::fs::create_dir_all(dir)
            .map_err(|error| format!("cannot create {}: {error}", dir.display()))?;
        let albedo_bytes = encode_png(self.width, self.height, &self.albedo)?;
        let normal_bytes = encode_png(self.width, self.height, &self.normal_depth)?;
        std::fs::write(dir.join("albedo.png"), &albedo_bytes)
            .map_err(|error| format!("cannot write albedo.png: {error}"))?;
        std::fs::write(dir.join("normal_depth.png"), &normal_bytes)
            .map_err(|error| format!("cannot write normal_depth.png: {error}"))?;
        let text = serde_json::to_string_pretty(&self.descriptor_with_shader(primary))
            .map_err(|error| format!("cannot write card JSON: {error}"))?;
        let json_path = dir.join("impostor.json");
        std::fs::write(&json_path, format!("{text}\n"))
            .map_err(|error| format!("cannot write {}: {error}", json_path.display()))?;
        std::fs::write(dir.join("impostor.wgsl"), IMPOSTOR_WGSL)
            .map_err(|error| format!("cannot write impostor.wgsl: {error}"))?;
        std::fs::write(dir.join("impostor.wesl"), IMPOSTOR_WESL)
            .map_err(|error| format!("cannot write impostor.wesl: {error}"))?;
        std::fs::write(dir.join("README.md"), IMPOSTOR_README)
            .map_err(|error| format!("cannot write card README.md: {error}"))?;

        let example = dir.join("bevy_impostor");
        let assets = example.join("assets").join("impostor");
        std::fs::create_dir_all(&assets)
            .map_err(|error| format!("cannot create {}: {error}", assets.display()))?;
        std::fs::create_dir_all(example.join("src"))
            .map_err(|error| format!("cannot create {}: {error}", example.display()))?;
        std::fs::write(example.join("Cargo.toml"), BEVY_IMPOSTOR_CARGO)
            .map_err(|error| format!("cannot write bevy_impostor/Cargo.toml: {error}"))?;
        std::fs::write(example.join("src").join("main.rs"), self.example_main_rs())
            .map_err(|error| format!("cannot write bevy_impostor/src/main.rs: {error}"))?;
        std::fs::write(assets.join("albedo.png"), &albedo_bytes)
            .map_err(|error| format!("cannot write example albedo.png: {error}"))?;
        std::fs::write(assets.join("normal_depth.png"), &normal_bytes)
            .map_err(|error| format!("cannot write example normal_depth.png: {error}"))?;
        std::fs::write(assets.join("impostor.wesl"), IMPOSTOR_WESL)
            .map_err(|error| format!("cannot write example impostor.wesl: {error}"))?;
        Ok(())
    }

    /// The Bevy example `main.rs` with the bake constants filled in.
    pub fn example_main_rs(&self) -> String {
        let light = CARD_LIGHT.normalize();
        let flags = self.flags();
        let mut text = BEVY_IMPOSTOR_MAIN.to_string();
        for (token, value) in [
            ("@CENTER_X@", self.center[0]),
            ("@CENTER_Y@", self.center[1]),
            ("@CENTER_Z@", self.center[2]),
            ("@RADIUS@", self.radius),
            ("@VIEWS_X@", self.azimuth_views as f32),
            ("@VIEWS_Y@", self.elevation_views as f32),
            ("@CELL@", self.cell as f32),
            ("@FLAGS@", flags as f32),
            ("@PARALLAX_MAX@", PARALLAX_MAX),
            ("@AMBIENT@", CARD_AMBIENT),
            ("@DIFFUSE@", CARD_DIFFUSE),
            ("@SPECULAR@", CARD_SPECULAR),
            ("@LIGHT_X@", light.x),
            ("@LIGHT_Y@", light.y),
            ("@LIGHT_Z@", light.z),
        ] {
            text = text.replace(token, &f32_literal(value));
        }
        text
    }
}

struct SceneTri {
    corners: [Vec3; 3],
    normals: [Vec3; 3],
    color: Vec3,
    double_sided: bool,
}

/// Bake the mesh and hair layer into a card atlas.
pub fn bake(mesh: &Mesh, hair: &Hair, settings: CardSettings) -> Result<CardBake, String> {
    settings.validate()?;
    let baked = bake::bake(mesh, hair).map_err(|problem| format!("cannot bake: {problem}"))?;
    let mesh_tri = baked.mesh;
    let hair_tri = baked.hair;
    let mesh_triangles = mesh_tri.triangle_count();
    let hair_triangles = hair_tri.triangle_count();
    if mesh_triangles == 0 && hair_triangles == 0 {
        return Err("nothing to bake: the mesh and hair are empty".into());
    }

    let mut tris = Vec::with_capacity(mesh_triangles + hair_triangles);
    push_scene_tris(
        &mut tris,
        &mesh_tri,
        Vec3::new(
            linear_to_srgb(MESH_BASE_COLOR[0]),
            linear_to_srgb(MESH_BASE_COLOR[1]),
            linear_to_srgb(MESH_BASE_COLOR[2]),
        ),
        false,
    )?;
    let hair_color = hair.settings().color;
    push_scene_tris(
        &mut tris,
        &hair_tri,
        Vec3::new(
            hair_color[0] as f32 / 255.0,
            hair_color[1] as f32 / 255.0,
            hair_color[2] as f32 / 255.0,
        ),
        true,
    )?;

    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for tri in &tris {
        for corner in tri.corners {
            min = min.min(corner);
            max = max.max(corner);
        }
    }
    let center = (min + max) * 0.5;
    let mut radius = 0.0f32;
    for tri in &tris {
        for corner in tri.corners {
            radius = radius.max(corner.distance(center));
        }
    }
    if !radius.is_finite() || radius <= 1e-6 {
        return Err("the scene has no size to bake".into());
    }

    let width = settings.width();
    let height = settings.height();
    let cell = settings.cell;
    let mut albedo = vec![0u8; width * height * 4];
    let mut normal_depth = vec![0u8; width * height * 4];
    let mut cells = Vec::with_capacity(settings.azimuth_views * settings.elevation_views);
    let scale = ((cell as f32) * 0.5 - CARD_GUTTER_PX).max(1.0) / radius;
    let quick = settings.is_quick();
    let edge_px = CARD_GUTTER_PX;

    for row in 0..settings.elevation_views {
        for column in 0..settings.azimuth_views {
            let azimuth = if quick {
                0.0
            } else {
                std::f32::consts::TAU * column as f32 / settings.azimuth_views as f32
            };
            let elevation = if quick {
                0.0
            } else {
                match settings.coverage {
                    Coverage::Hemi => {
                        std::f32::consts::FRAC_PI_2 * (row as f32 + 0.5)
                            / settings.elevation_views as f32
                    }
                    Coverage::Full => {
                        -std::f32::consts::FRAC_PI_2
                            + std::f32::consts::PI * (row as f32 + 0.5)
                                / settings.elevation_views as f32
                    }
                }
            };
            let direction = Vec3::new(
                elevation.cos() * azimuth.sin(),
                elevation.sin(),
                elevation.cos() * azimuth.cos(),
            )
            .normalize();
            let right = Vec3::Y.cross(direction).normalize_or_zero();
            let right = if right.length_squared() < 0.5 {
                Vec3::X
            } else {
                right
            };
            let up = direction.cross(right).normalize();

            let origin_x = column * cell;
            let origin_y = row * cell;
            let mut cell_depth = vec![f32::NEG_INFINITY; cell * cell];
            // Transparent pixels keep a neutral +Z normal and depth 0.5, so
            // bilinear filtering at the silhouette does not pull depth to 0.
            for py in 0..cell {
                for px in 0..cell {
                    let index = ((origin_y + py) * width + origin_x + px) * 4;
                    normal_depth[index] = 128;
                    normal_depth[index + 1] = 128;
                    normal_depth[index + 2] = 255;
                    normal_depth[index + 3] = 128;
                }
            }

            for tri in &tris {
                let mut screen = [(0.0f32, 0.0f32, 0.0f32); 3];
                for (slot, corner) in tri.corners.iter().enumerate() {
                    let local = *corner - center;
                    let x = local.dot(right) * scale + cell as f32 * 0.5;
                    let y = cell as f32 * 0.5 - local.dot(up) * scale;
                    let z = local.dot(direction);
                    screen[slot] = (x, y, z);
                }
                let face_normal = (tri.corners[1] - tri.corners[0])
                    .cross(tri.corners[2] - tri.corners[0])
                    .normalize_or_zero();
                let normal_flip = tri.double_sided && face_normal.dot(direction) < 0.0;

                let denom = edge(screen[0], screen[1], screen[2]);
                if denom.abs() < 1e-9 {
                    continue;
                }
                let min_x = screen
                    .iter()
                    .map(|p| p.0)
                    .fold(f32::INFINITY, f32::min)
                    .floor()
                    .max(edge_px) as usize;
                let max_x = screen
                    .iter()
                    .map(|p| p.0)
                    .fold(f32::NEG_INFINITY, f32::max)
                    .ceil()
                    .min((cell as f32) - edge_px)
                    .max(edge_px) as usize;
                let min_y = screen
                    .iter()
                    .map(|p| p.1)
                    .fold(f32::INFINITY, f32::min)
                    .floor()
                    .max(edge_px) as usize;
                let max_y = screen
                    .iter()
                    .map(|p| p.1)
                    .fold(f32::NEG_INFINITY, f32::max)
                    .ceil()
                    .min((cell as f32) - edge_px)
                    .max(edge_px) as usize;
                if min_x > max_x || min_y > max_y {
                    continue;
                }

                for py in min_y..=max_y {
                    for px in min_x..=max_x {
                        let sample = (px as f32 + 0.5, py as f32 + 0.5, 0.0);
                        let w0 = edge(screen[1], screen[2], sample) / denom;
                        let w1 = edge(screen[2], screen[0], sample) / denom;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < -1e-6 || w1 < -1e-6 || w2 < -1e-6 {
                            continue;
                        }
                        let z = w0 * screen[0].2 + w1 * screen[1].2 + w2 * screen[2].2;
                        let local_index = py * cell + px;
                        if z <= cell_depth[local_index] {
                            continue;
                        }
                        cell_depth[local_index] = z;
                        let mut normal =
                            (tri.normals[0] * w0 + tri.normals[1] * w1 + tri.normals[2] * w2)
                                .normalize_or_zero();
                        if normal_flip || (tri.double_sided && normal.dot(direction) < 0.0) {
                            normal = -normal;
                        }
                        // Albedo is unlit. The card shader relights it with the
                        // baked normal and the scene light.
                        let color = tri.color;
                        let index = ((origin_y + py) * width + origin_x + px) * 4;
                        albedo[index] = (color.x * 255.0).clamp(0.0, 255.0) as u8;
                        albedo[index + 1] = (color.y * 255.0).clamp(0.0, 255.0) as u8;
                        albedo[index + 2] = (color.z * 255.0).clamp(0.0, 255.0) as u8;
                        albedo[index + 3] = 255;
                        let normal_encoded = normal * 0.5 + Vec3::splat(0.5);
                        normal_depth[index] = (normal_encoded.x * 255.0).clamp(0.0, 255.0) as u8;
                        normal_depth[index + 1] =
                            (normal_encoded.y * 255.0).clamp(0.0, 255.0) as u8;
                        normal_depth[index + 2] =
                            (normal_encoded.z * 255.0).clamp(0.0, 255.0) as u8;
                        let depth_value = (0.5 - z / (2.0 * radius)).clamp(0.0, 1.0);
                        normal_depth[index + 3] = (depth_value * 255.0).round() as u8;
                    }
                }
            }

            // Colour bleed: fill the RGB of transparent pixels next to content
            // from covered neighbours, four rings outward (the 4 px gutter).
            // Alpha stays 0, so the cut-out outline does not move.
            let mut bled = vec![false; cell * cell];
            for _ in 0..4 {
                let mut next = bled.clone();
                for py in 1..cell - 1 {
                    for px in 1..cell - 1 {
                        let local = py * cell + px;
                        if bled[local] {
                            continue;
                        }
                        let index = ((origin_y + py) * width + origin_x + px) * 4;
                        if albedo[index + 3] != 0 {
                            continue;
                        }
                        let mut sum = [0u32; 6];
                        let mut count = 0u32;
                        for (nx, ny) in [(px - 1, py), (px + 1, py), (px, py - 1), (px, py + 1)] {
                            let neighbour = ny * cell + nx;
                            let nindex = ((origin_y + ny) * width + origin_x + nx) * 4;
                            if albedo[nindex + 3] == 0 && !bled[neighbour] {
                                continue;
                            }
                            let weight = if albedo[nindex + 3] != 0 { 2 } else { 1 };
                            for c in 0..3 {
                                sum[c] += albedo[nindex + c] as u32 * weight;
                                sum[3 + c] += normal_depth[nindex + c] as u32 * weight;
                            }
                            count += weight;
                        }
                        if count == 0 {
                            continue;
                        }
                        for c in 0..3 {
                            albedo[index + c] = (sum[c] / count) as u8;
                            normal_depth[index + c] = (sum[3 + c] / count) as u8;
                        }
                        next[local] = true;
                    }
                }
                bled = next;
            }

            let covered = cell_depth.iter().filter(|z| z.is_finite()).count();
            cells.push(CardCell {
                index: row * settings.azimuth_views + column,
                column,
                row,
                azimuth_deg: azimuth.to_degrees(),
                elevation_deg: elevation.to_degrees(),
                direction: direction.to_array(),
                coverage: covered,
            });
        }
    }

    Ok(CardBake {
        width,
        height,
        cell,
        azimuth_views: settings.azimuth_views,
        elevation_views: settings.elevation_views,
        coverage: settings.coverage.name(),
        center: center.to_array(),
        radius,
        mesh_triangles,
        hair_triangles,
        triangles: mesh_triangles + hair_triangles,
        albedo,
        normal_depth,
        cells,
    })
}

fn push_scene_tris(
    out: &mut Vec<SceneTri>,
    tri: &crate::tri::TriMesh,
    color: Vec3,
    double_sided: bool,
) -> Result<(), String> {
    if !tri.indices.len().is_multiple_of(3) {
        return Err("triangle list is not a whole number of triangles".into());
    }
    for chunk in tri.indices.as_chunks::<3>().0 {
        let mut corners = [Vec3::ZERO; 3];
        let mut normals = [Vec3::Y; 3];
        for (slot, index) in [chunk[0], chunk[1], chunk[2]].into_iter().enumerate() {
            let position = tri
                .positions
                .get(index as usize)
                .ok_or("triangle index points past its vertices")?;
            let normal = tri
                .normals
                .get(index as usize)
                .ok_or("triangle index points past its normals")?;
            let position = Vec3::from_array(*position);
            let normal = Vec3::from_array(*normal);
            if !position.is_finite() || !normal.is_finite() {
                return Err("cannot bake: a position or normal is not finite".into());
            }
            corners[slot] = position;
            normals[slot] = normal;
        }
        out.push(SceneTri {
            corners,
            normals,
            color,
            double_sided,
        });
    }
    Ok(())
}

fn edge(a: (f32, f32, f32), b: (f32, f32, f32), p: (f32, f32, f32)) -> f32 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

fn encode_png(width: usize, height: usize, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|error| format!("cannot encode card PNG: {error}"))?;
        writer
            .write_image_data(rgba)
            .map_err(|error| format!("cannot encode card PNG: {error}"))?;
    }
    Ok(bytes)
}

fn f32_literal(value: f32) -> String {
    let text = format!("{value:?}");
    if text.contains('.') || text.contains('e') || text.contains('E') {
        text
    } else {
        format!("{text}.0")
    }
}

/// Unit direction for an azimuth and elevation in radians: azimuth 0 faces +Z
/// and turns toward +X; elevation 0 is the horizon and +PI/2 is +Y.
pub fn direction_from_angles(azimuth: f32, elevation: f32) -> Vec3 {
    Vec3::new(
        elevation.cos() * azimuth.sin(),
        elevation.sin(),
        elevation.cos() * azimuth.cos(),
    )
    .normalize()
}

/// Camera right and up vectors for a view along `direction`, matching the
/// bake: right = Y x direction (or Z x direction at the poles), up = direction
/// x right.
pub fn card_basis(direction: Vec3) -> (Vec3, Vec3) {
    let direction = direction.normalize_or_zero();
    let up_hint = if direction.y.abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let right = up_hint.cross(direction).normalize_or_zero();
    let right = if right.length_squared() < 0.5 {
        Vec3::X
    } else {
        right
    };
    let up = direction.cross(right).normalize();
    (right, up)
}

/// Gutter inside one cell as a fraction of the cell (capped for tiny cells).
pub fn gutter_inset(cell: usize) -> f32 {
    (CARD_GUTTER_PX / cell.max(1) as f32).clamp(0.0, 0.45)
}

/// Parallax shift in cell units for a surface depth (0 is the near pole, 0.5
/// the card plane, 1 the far pole), clamped to `limit` (PARALLAX_MAX). It
/// mirrors the shift in `impostor.wgsl` and `impostor.wesl`.
pub fn parallax_shift(
    cell_dir: Vec3,
    view_dir: Vec3,
    right: Vec3,
    up: Vec3,
    depth: f32,
    inset: f32,
    limit: f32,
) -> [f32; 2] {
    let delta = cell_dir.normalize_or_zero() - view_dir.normalize_or_zero();
    let k = 2.0 * (0.5 - inset) * (0.5 - depth.clamp(0.0, 1.0));
    let mut shift = [-k * delta.dot(right), k * delta.dot(up)];
    let len = (shift[0] * shift[0] + shift[1] * shift[1]).sqrt();
    let limit = limit.max(0.0);
    if len > limit && len > 1e-6 {
        let scale = limit / len;
        shift[0] *= scale;
        shift[1] *= scale;
    }
    shift
}

/// One check direction with its angles in degrees.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct CardDirection {
    pub azimuth_deg: f32,
    pub elevation_deg: f32,
    pub direction: [f32; 3],
}

/// Sixteen check directions: eight azimuths 45 degrees apart, at two
/// elevations that sit between the elevation rows of the default card, so
/// every angle exercises view blending. Hemisphere cards stay above the
/// horizon; full-sphere cards add a ring below it.
pub fn check_direction_list(coverage: Coverage) -> Vec<CardDirection> {
    let elevations: [f32; 2] = match coverage {
        Coverage::Hemi => [22.5, 67.5],
        Coverage::Full => [33.5, -33.5],
    };
    let mut directions = Vec::with_capacity(16);
    for elevation in elevations {
        for column in 0..8 {
            let azimuth = column as f32 * 45.0;
            let direction = direction_from_angles(azimuth.to_radians(), elevation.to_radians());
            directions.push(CardDirection {
                azimuth_deg: azimuth,
                elevation_deg: elevation,
                direction: direction.to_array(),
            });
        }
    }
    directions
}

/// Sixteen check directions as unit vectors.
pub fn check_directions(coverage: Coverage) -> Vec<Vec3> {
    check_direction_list(coverage)
        .into_iter()
        .map(|entry| Vec3::from_array(entry.direction))
        .collect()
}

/// Result of checking an exported card folder on disk.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CardExportCheck {
    pub ok: bool,
    pub width: usize,
    pub height: usize,
    pub views_x: usize,
    pub views_y: usize,
    pub cell: usize,
    pub cells: usize,
    pub cells_with_coverage: usize,
    pub json_png_sizes_ok: bool,
    pub shaders_ok: bool,
    pub example_ok: bool,
    pub problems: Vec<String>,
}

/// Check an exported card folder: `impostor.json` agrees with both PNG sizes
/// and cell counts, every cell has coverage, both shaders are present with the
/// shipped text, and the Bevy example crate and its assets are present.
pub fn verify_export(dir: &Path) -> Result<CardExportCheck, String> {
    let mut problems = Vec::new();
    let json_path = dir.join("impostor.json");
    let text = std::fs::read_to_string(&json_path)
        .map_err(|error| format!("cannot read {}: {error}", json_path.display()))?;
    let json: Value =
        serde_json::from_str(&text).map_err(|error| format!("bad card JSON: {error}"))?;
    let number = |value: &Value, key: &str| -> usize {
        value.get(key).and_then(Value::as_u64).unwrap_or(0) as usize
    };
    let width = number(&json, "width");
    let height = number(&json, "height");
    let views_x = number(&json, "views_x");
    let views_y = number(&json, "views_y");
    let cell = number(&json, "cell");
    let png_size = |name: &str| -> Option<(usize, usize)> {
        let file = std::fs::File::open(dir.join(name)).ok()?;
        let decoder = png::Decoder::new(std::io::BufReader::new(file));
        let reader = decoder.read_info().ok()?;
        Some((reader.info().width as usize, reader.info().height as usize))
    };
    let albedo_size = png_size("albedo.png");
    let normal_size = png_size("normal_depth.png");
    let atlas = json
        .get("atlas_size")
        .and_then(Value::as_array)
        .map(|items| {
            (
                items.first().and_then(Value::as_u64).unwrap_or(0) as usize,
                items.get(1).and_then(Value::as_u64).unwrap_or(0) as usize,
            )
        });
    let mut json_png_sizes_ok = width > 0 && height == views_y * cell && width == views_x * cell;
    if atlas != Some((width, height)) {
        json_png_sizes_ok = false;
        problems.push(format!(
            "descriptor atlas_size {:?} does not match {width} x {height}",
            atlas
        ));
    }
    for (label, size) in [
        ("albedo.png", albedo_size),
        ("normal_depth.png", normal_size),
    ] {
        match size {
            Some(size) if size == (width, height) => {}
            Some((w, h)) => {
                json_png_sizes_ok = false;
                problems.push(format!(
                    "{label} is {w} x {h}, descriptor says {width} x {height}"
                ));
            }
            None => {
                json_png_sizes_ok = false;
                problems.push(format!("{label} is missing or not a PNG"));
            }
        }
    }

    let cells = json
        .get("cells")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let expected_cells = views_x * views_y;
    if cells.len() != expected_cells {
        problems.push(format!(
            "descriptor lists {} cells, expected {expected_cells}",
            cells.len()
        ));
    }
    let mut cells_with_coverage = 0usize;
    for (index, cell) in cells.iter().enumerate() {
        let coverage = cell.get("coverage").and_then(Value::as_u64).unwrap_or(0);
        if coverage > 0 {
            cells_with_coverage += 1;
        } else {
            problems.push(format!("cell {index} has no coverage"));
        }
        if cell.get("index").and_then(Value::as_u64) != Some(index as u64) {
            problems.push(format!("cell {index} has the wrong index"));
        }
    }
    let mut shaders_ok = true;
    for (name, expected) in [
        ("impostor.wgsl", IMPOSTOR_WGSL),
        ("impostor.wesl", IMPOSTOR_WESL),
    ] {
        match std::fs::read_to_string(dir.join(name)) {
            Ok(text) if text == expected => {}
            Ok(_) => {
                shaders_ok = false;
                problems.push(format!("{name} does not match the shipped shader"));
            }
            Err(_) => {
                shaders_ok = false;
                problems.push(format!("{name} is missing"));
            }
        }
    }

    let example = dir.join("bevy_impostor");
    let mut example_ok = true;
    for relative in [
        "Cargo.toml",
        "src/main.rs",
        "assets/impostor/albedo.png",
        "assets/impostor/normal_depth.png",
        "assets/impostor/impostor.wesl",
    ] {
        if !example.join(relative).is_file() {
            example_ok = false;
            problems.push(format!("bevy_impostor/{relative} is missing"));
        }
    }
    let example_main = example.join("src/main.rs");
    if let Ok(text) = std::fs::read_to_string(&example_main)
        && text.contains('@')
    {
        example_ok = false;
        problems.push("bevy_impostor/src/main.rs has an unfilled token".to_string());
    }
    if !dir.join("README.md").is_file() {
        example_ok = false;
        problems.push("README.md is missing".to_string());
    }

    let ok = problems.is_empty() && json_png_sizes_ok && shaders_ok && example_ok;
    Ok(CardExportCheck {
        ok,
        width,
        height,
        views_x,
        views_y,
        cell,
        cells: cells.len(),
        cells_with_coverage,
        json_png_sizes_ok,
        shaders_ok,
        example_ok,
        problems,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hair::HairSettings;
    use crate::mesh::{FaceId, Selection, primitives};

    fn cube_and_hair() -> (Mesh, Hair) {
        let mesh = primitives::cube(1.0);
        let mut hair = Hair::new(HairSettings {
            count: 6,
            segments: 3,
            length: 0.25,
            width: 0.02,
            curl: 0.1,
            seed: 4,
            color: [60, 40, 30],
            roughness: 0.6,
            ..HairSettings::default()
        });
        hair.grow(&mesh, &Selection::faces([FaceId::new(0)]))
            .expect("grow");
        (mesh, hair)
    }

    fn small_settings() -> CardSettings {
        CardSettings {
            azimuth_views: 4,
            elevation_views: 2,
            cell: MIN_CELL,
            coverage: Coverage::Hemi,
        }
    }

    #[test]
    fn bake_includes_hair_ribbons_and_counts() {
        let (mesh, hair) = cube_and_hair();
        let settings = small_settings();
        let card = bake(&mesh, &hair, settings).expect("bake");
        assert_eq!(card.width, 4 * MIN_CELL);
        assert_eq!(card.height, 2 * MIN_CELL);
        assert_eq!(card.albedo.len(), card.width * card.height * 4);
        assert_eq!(card.normal_depth.len(), card.albedo.len());
        assert_eq!(card.cells.len(), 8);
        assert_eq!(card.mesh_triangles, mesh.triangle_count());
        assert_eq!(card.hair_triangles, hair.triangle_count());
        assert_eq!(card.triangles, card.mesh_triangles + card.hair_triangles);
        assert!(
            card.cells.iter().all(|cell| cell.coverage > 0),
            "every cell has coverage: {:?}",
            card.cells.iter().map(|c| c.coverage).collect::<Vec<_>>()
        );
        assert!(card.total_coverage() > mesh.triangle_count());

        let mesh_only = bake(&mesh, &Hair::default(), settings).expect("mesh only");
        assert_ne!(
            card.albedo, mesh_only.albedo,
            "hair changes the baked atlas"
        );
        assert_eq!(mesh_only.hair_triangles, 0);
        let changed = card
            .albedo
            .iter()
            .zip(&mesh_only.albedo)
            .filter(|(a, b)| a != b)
            .count();
        assert!(changed > 0, "hair must add visible pixels");
    }

    #[test]
    fn card_export_writes_pngs_and_descriptor() {
        let (mesh, hair) = cube_and_hair();
        let card = bake(&mesh, &hair, small_settings()).expect("bake");
        let dir = std::env::temp_dir().join(format!(
            "simp-card-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("main")
        ));
        let _ = std::fs::remove_dir_all(&dir);
        card.write_dir(&dir).expect("write card");
        let albedo = std::fs::read(dir.join("albedo.png")).expect("albedo.png");
        let normal = std::fs::read(dir.join("normal_depth.png")).expect("normal_depth.png");
        let png_width =
            |bytes: &[u8]| u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let png_height =
            |bytes: &[u8]| u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        assert_eq!(png_width(&albedo) as usize, card.width);
        assert_eq!(png_height(&albedo) as usize, card.height);
        assert_eq!(png_width(&normal) as usize, card.width);
        assert_eq!(png_height(&normal) as usize, card.height);

        let text = std::fs::read_to_string(dir.join("impostor.json")).expect("json");
        let json: Value = serde_json::from_str(&text).expect("parse json");
        assert_eq!(json["cell"], json!(MIN_CELL));
        assert_eq!(json["atlas_size"], json!([card.width, card.height]));
        assert_eq!(json["albedo"], "albedo.png");
        assert_eq!(json["normal_depth"], "normal_depth.png");
        assert_eq!(json["hair_triangles"], hair.triangle_count());
        assert_eq!(json["views_x"], 4);
        assert_eq!(json["views_y"], 2);
        assert_eq!(json["cells"].as_array().expect("cells").len(), 8);
        assert_eq!(json["preset"], "full");
        assert_eq!(json["shaders"]["bevy"], "impostor.wesl");
        assert_eq!(json["shaders"]["wgsl"], "impostor.wgsl");
        assert_eq!(json["shaders"]["primary"], "bevy");
        assert_eq!(json["flags"], 3);
        assert_eq!(json["gutter_px"], json!(CARD_GUTTER_PX));
        assert_eq!(json["parallax_max"], json!(PARALLAX_MAX));
        assert_eq!(
            std::fs::read_to_string(dir.join("impostor.wgsl")).unwrap(),
            IMPOSTOR_WGSL
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("impostor.wesl")).unwrap(),
            IMPOSTOR_WESL
        );
        assert!(dir.join("README.md").is_file());
        let example_main = std::fs::read_to_string(dir.join("bevy_impostor/src/main.rs"))
            .expect("example main.rs");
        assert!(!example_main.contains("@CENTER_X@"), "tokens filled");
        assert!(example_main.contains("const RADIUS: f32 = "));
        assert!(dir.join("bevy_impostor/Cargo.toml").is_file());
        assert!(
            dir.join("bevy_impostor/assets/impostor/albedo.png")
                .is_file()
        );
        assert!(
            dir.join("bevy_impostor/assets/impostor/normal_depth.png")
                .is_file()
        );
        assert!(
            dir.join("bevy_impostor/assets/impostor/impostor.wesl")
                .is_file()
        );

        let report = verify_export(&dir).expect("verify export");
        assert!(report.ok, "export check problems: {:?}", report.problems);
        assert!(report.json_png_sizes_ok);
        assert!(report.shaders_ok);
        assert!(report.example_ok);
        assert_eq!(report.cells_with_coverage, 8);
        assert_eq!(report.width, card.width);
        assert_eq!(report.height, card.height);

        // A descriptor that disagrees with the PNGs is caught.
        let mut bad_json: Value = serde_json::from_str(&text).unwrap();
        bad_json["width"] = json!(card.width + 1);
        bad_json["atlas_size"] = json!([card.width + 1, card.height]);
        std::fs::write(dir.join("impostor.json"), bad_json.to_string()).unwrap();
        let bad = verify_export(&dir).expect("verify bad export");
        assert!(!bad.ok);
        assert!(!bad.json_png_sizes_ok);
        assert!(
            bad.problems.iter().any(|p| p.contains("descriptor says")),
            "{:?}",
            bad.problems
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn quick_card_is_one_cell_and_albedo_is_unlit() {
        let mesh = primitives::cube(1.0);
        let settings = CardSettings {
            cell: MIN_CELL,
            ..CardSettings::quick()
        };
        let card = bake(&mesh, &Hair::default(), settings).expect("quick bake");
        assert_eq!(card.width, MIN_CELL);
        assert_eq!(card.height, MIN_CELL);
        assert_eq!(card.cells.len(), 1);
        assert_eq!(card.preset_name(), "quick");
        assert_eq!(card.flags(), 0);
        assert!(card.cells[0].coverage > 0);
        assert!(card.cells[0].azimuth_deg.abs() < 1e-4);
        assert!(card.cells[0].elevation_deg.abs() < 1e-4);
        assert_eq!(card.descriptor()["preset"], "quick");

        // Unlit albedo: every covered cube pixel has the exact base colour.
        let expected = [
            (linear_to_srgb(MESH_BASE_COLOR[0]) * 255.0) as u8,
            (linear_to_srgb(MESH_BASE_COLOR[1]) * 255.0) as u8,
            (linear_to_srgb(MESH_BASE_COLOR[2]) * 255.0) as u8,
        ];
        let mut covered = 0usize;
        for pixel in card.albedo.as_chunks::<4>().0 {
            if pixel[3] == 255 {
                assert_eq!(&pixel[..3], &expected);
                covered += 1;
            }
        }
        assert!(covered > 2000, "covered {covered} pixels");
        // The cell border stays inside the 4 px gutter.
        let cell = MIN_CELL;
        for pixel in 0..cell {
            assert_eq!(card.albedo[(cell - 1) * cell * 4 + pixel * 4 + 3], 0);
            assert_eq!(card.albedo[pixel * 4 + 3], 0);
        }
        assert_eq!(
            bake(&mesh, &Hair::default(), CardSettings::quick())
                .unwrap()
                .cells
                .len(),
            1
        );
    }

    #[test]
    fn parallax_shift_stays_inside_the_clamp() {
        let inset = gutter_inset(DEFAULT_CELL);
        let limit = PARALLAX_MAX;
        let mut raw_over = false;
        let mut max_clamped = 0.0f32;
        for view in check_directions(Coverage::Full) {
            let (right, up) = card_basis(view);
            for column in 0..8 {
                for elevation in [-70.0f32, -30.0, 0.0, 30.0, 70.0] {
                    let cell = direction_from_angles(
                        (column as f32 * 45.0).to_radians(),
                        elevation.to_radians(),
                    );
                    for depth in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
                        let raw = parallax_shift(cell, view, right, up, depth, inset, 1000.0);
                        if (raw[0] * raw[0] + raw[1] * raw[1]).sqrt() > limit {
                            raw_over = true;
                        }
                        let shift = parallax_shift(cell, view, right, up, depth, inset, limit);
                        let len = (shift[0] * shift[0] + shift[1] * shift[1]).sqrt();
                        assert!(len <= limit + 1e-5, "shift {len} exceeds {limit}");
                        max_clamped = max_clamped.max(len);
                    }
                }
            }
        }
        assert!(raw_over, "the clamp must be active at wide cell angles");
        assert!(max_clamped > 0.05, "parallax must move samples");
    }

    #[test]
    fn bad_settings_incomplete_hair_and_empty_scene_are_refused() {
        let (mesh, hair) = cube_and_hair();
        let bad = CardSettings {
            azimuth_views: 2,
            ..small_settings()
        };
        assert!(bake(&mesh, &hair, bad).is_err());
        let bad = CardSettings {
            cell: 64,
            ..small_settings()
        };
        assert!(bake(&mesh, &hair, bad).is_err());
        assert!(CardSettings::parse_views("8x").is_err());
        assert_eq!(CardSettings::parse_views("8x4").unwrap(), (8, 4));
        assert!(bake(&Mesh::default(), &Hair::default(), small_settings()).is_err());
        let bad = CardSettings {
            azimuth_views: 1,
            elevation_views: 4,
            ..small_settings()
        };
        assert!(
            bake(&mesh, &hair, bad).is_err(),
            "1 x 4 is not a quick card"
        );

        let mut broken = hair;
        broken.guides_mut().push(crate::hair::Guide {
            points: vec![Vec3::Y],
            root_normal: Vec3::Y,
        });
        let error = bake(&mesh, &broken, small_settings()).expect_err("incomplete hair");
        assert!(error.contains("at least 2 points"), "{error}");
    }

    #[test]
    fn wgsl_and_wesl_share_the_card_search_logic() {
        let block = |source: &str, start: &str, end: &str| {
            let from = source.find(start).expect("shader block start");
            let to = from + source[from..].find(end).expect("shader block end");
            source[from..to].to_string()
        };
        let search = ("    var t = 0.0;", "    let p = q + dir * t;");
        let seen = (
            "        if (parallax && !fallback) {",
            "        // Downweight cells",
        );
        let helper = ("const FIXED_POINT_MISS: f32", "\n@fragment");
        for (start, end) in [search, seen, helper] {
            assert_eq!(
                block(IMPOSTOR_WGSL, start, end),
                block(IMPOSTOR_WESL, start, end),
                "WGSL and WESL differ in the block starting at {start:?}"
            );
        }
    }
}
