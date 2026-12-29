//! Headless Bevy 0.20 app: load the painted GLB, inspect assets and render.

use crate::fixture::{
    EXPECTED_SIZE, EXPECTED_TEXTURE, FACE_COLORS, SIZE_TOLERANCE, expected_mr_bytes,
};
use crate::render_check::{SHOT_H, SHOT_W, check_render};
use bevy::app::{AppExit, ScheduleRunnerPlugin};
use bevy::asset::AssetPlugin;
use bevy::camera::RenderTarget;
use bevy::ecs::system::SystemParam;
use bevy::gltf::{GltfAssetLabel, GltfMaterial, GltfMesh};
use bevy::image::Image;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use bevy::render::renderer::RenderAdapterInfo;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::render::view::{DebandDither, Tonemapping};
use bevy::window::{ExitCondition, WindowPlugin};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const TIMEOUT_SECS: u64 = 120;
const SCENE_WAIT_FRAMES: u32 = 60;

#[derive(Resource)]
struct CheckConfig {
    glb_file: String,
    png_path: PathBuf,
}

#[derive(Resource)]
struct Check {
    frame: u32,
    started: Instant,
    gltf: Handle<Gltf>,
    image: Handle<Image>,
    loaded_printed: bool,
    scene_wait_frames: u32,
    inspected: bool,
    shot_at: Option<u32>,
    shot_requested: bool,
    finished: bool,
    checks: usize,
    failures: Vec<String>,
}

impl Check {
    fn record(&mut self, ok: bool, message: String) {
        self.checks += 1;
        if ok {
            println!("[bevy-glb-check] ok   {message}");
        } else {
            println!("[bevy-glb-check] FAIL {message}");
            self.failures.push(message);
        }
    }
}

#[derive(SystemParam)]
struct AssetRefs<'w> {
    gltf_assets: Res<'w, Assets<Gltf>>,
    gltf_meshes: Res<'w, Assets<GltfMesh>>,
    gltf_materials: Res<'w, Assets<GltfMaterial>>,
    meshes: Res<'w, Assets<Mesh>>,
    std_materials: Res<'w, Assets<StandardMaterial>>,
    images: Res<'w, Assets<Image>>,
}

#[derive(SystemParam)]
struct SceneRefs<'w, 's> {
    meshes: Query<'w, 's, &'static Mesh3d>,
    materials: Query<'w, 's, &'static MeshMaterial3d<StandardMaterial>>,
}

pub fn run_bevy(glb_path: &Path, png_path: &Path) -> AppExit {
    let glb_dir = glb_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let glb_file = glb_path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "paint-cube.glb".to_string());
    let config = CheckConfig {
        glb_file,
        png_path: png_path.to_path_buf(),
    };

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: glb_dir.to_string_lossy().into_owned(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .disable::<PipelinedRenderingPlugin>(),
        )
        .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_millis(16)))
        .insert_resource(ClearColor(Color::srgb(0.07, 0.07, 0.09)))
        .insert_resource(GlobalAmbientLight {
            color: Color::WHITE,
            brightness: 150.0,
            ..default()
        })
        .insert_resource(config)
        .add_systems(Startup, setup)
        .add_systems(Update, (inspect_assets, render_tick).chain())
        .run()
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    asset_server: Res<AssetServer>,
    config: Res<CheckConfig>,
) {
    let mut image = Image::new_target_texture(SHOT_W, SHOT_H, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let image = images.add(image);

    commands.spawn((
        Camera3d::default(),
        RenderTarget::Image(image.clone().into()),
        Tonemapping::None,
        DebandDither::Disabled,
        Transform::from_xyz(2.0, 1.5, 2.4).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Key light from upper-left-front, plus a dim fill from the right.
    commands.spawn((
        DirectionalLight {
            illuminance: 6000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(-2.5, 3.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 2000.0,
            color: Color::srgb(0.8, 0.9, 1.0),
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(3.0, 1.0, -1.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    let gltf = asset_server.load(config.glb_file.clone());
    commands.spawn(WorldAssetRoot(
        asset_server.load(GltfAssetLabel::Scene(0).from_asset(config.glb_file.clone())),
    ));
    commands.insert_resource(Check {
        frame: 0,
        started: Instant::now(),
        gltf,
        image,
        loaded_printed: false,
        scene_wait_frames: 0,
        inspected: false,
        shot_at: None,
        shot_requested: false,
        finished: false,
        checks: 0,
        failures: Vec::new(),
    });
}

fn inspect_assets(
    mut state: ResMut<Check>,
    asset_server: Res<AssetServer>,
    assets: AssetRefs,
    scene: SceneRefs,
    adapter_info: Option<Res<RenderAdapterInfo>>,
    mut exit: MessageWriter<AppExit>,
) {
    if state.inspected || state.finished {
        return;
    }
    if state.started.elapsed().as_secs() > TIMEOUT_SECS {
        eprintln!("[bevy-glb-check] TIMEOUT waiting for GLB load");
        state.record(false, "timed out waiting for GLB load".to_string());
        finish(&mut state, &mut exit);
        return;
    }
    if asset_server.load_state(&state.gltf).is_failed() {
        state.record(false, "GLB failed to load".to_string());
        finish(&mut state, &mut exit);
        return;
    }
    if !asset_server.is_loaded_with_dependencies(&state.gltf) {
        return;
    }
    let Some(gltf) = assets.gltf_assets.get(&state.gltf) else {
        return;
    };
    if !state.loaded_printed {
        state.loaded_printed = true;
        if let Some(info) = &adapter_info {
            println!(
                "[bevy-glb-check] adapter: {} ({:?})",
                info.name, info.backend
            );
        }
        println!(
            "[bevy-glb-check] gltf loaded at frame {}: scenes={} meshes={} materials={}",
            state.frame,
            gltf.scenes.len(),
            gltf.meshes.len(),
            gltf.materials.len()
        );
    }
    if gltf.scenes.is_empty() || gltf.meshes.is_empty() {
        state.record(
            false,
            format!(
                "GLB has {} scene(s) and {} mesh(es)",
                gltf.scenes.len(),
                gltf.meshes.len()
            ),
        );
        finish(&mut state, &mut exit);
        return;
    }

    let mesh_entities = scene.meshes.iter().count();
    if mesh_entities == 0 {
        state.scene_wait_frames += 1;
        if state.scene_wait_frames > SCENE_WAIT_FRAMES {
            state.record(false, "scene spawned no mesh entities".to_string());
            finish(&mut state, &mut exit);
        }
        return;
    }

    let mut missing = Vec::new();
    for mesh_handle in &gltf.meshes {
        let Some(gltf_mesh) = assets.gltf_meshes.get(mesh_handle) else {
            missing.push("GltfMesh".to_string());
            continue;
        };
        for primitive in &gltf_mesh.primitives {
            if assets.meshes.get(&primitive.mesh).is_none() {
                missing.push("Mesh".to_string());
            }
            if let Some(material) = &primitive.material
                && assets.gltf_materials.get(material).is_none()
            {
                missing.push("GltfMaterial".to_string());
            }
        }
    }
    if !missing.is_empty() {
        state.record(
            false,
            format!("missing loaded assets: {}", missing.join(", ")),
        );
        finish(&mut state, &mut exit);
        return;
    }

    let mut checks = Vec::new();
    checks.push((
        gltf.scenes.len() == 1,
        format!("GLB has 1 scene (found {})", gltf.scenes.len()),
    ));
    checks.push((
        gltf.meshes.len() == 1,
        format!("GLB has 1 mesh (found {})", gltf.meshes.len()),
    ));
    checks.push((
        gltf.materials.len() == 1,
        format!("GLB has 1 material (found {})", gltf.materials.len()),
    ));
    checks.push((
        mesh_entities == 1,
        format!("scene spawned 1 mesh entity (found {mesh_entities})"),
    ));

    for mesh_handle in &gltf.meshes {
        let gltf_mesh = assets.gltf_meshes.get(mesh_handle).unwrap();
        for primitive in &gltf_mesh.primitives {
            let mesh = assets.meshes.get(&primitive.mesh).unwrap();
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            let mut vertex_count = 0usize;
            if let Some(VertexAttributeValues::Float32x3(positions)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            {
                vertex_count = positions.len();
                for position in positions {
                    for axis in 0..3 {
                        min[axis] = min[axis].min(position[axis]);
                        max[axis] = max[axis].max(position[axis]);
                    }
                }
            }
            let size = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
            let index_count = mesh.indices().map(|indices| indices.len()).unwrap_or(0);
            checks.push((
                vertex_count == 24 && index_count == 36,
                format!(
                    "mesh '{}': 24 vertices, 36 indices (found {vertex_count}/{index_count})",
                    gltf_mesh.name
                ),
            ));
            checks.push((
                size.iter()
                    .all(|extent| (extent - EXPECTED_SIZE).abs() <= SIZE_TOLERANCE),
                format!(
                    "metre size: {:.3}x{:.3}x{:.3} m (expected {EXPECTED_SIZE:.3} m)",
                    size[0], size[1], size[2]
                ),
            ));

            let normals = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
                Some(VertexAttributeValues::Float32x3(values)) => Some(values.clone()),
                _ => None,
            };
            let uvs = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
                Some(VertexAttributeValues::Float32x2(values)) => Some(values.clone()),
                _ => None,
            };
            let tangents = match mesh.attribute(Mesh::ATTRIBUTE_TANGENT) {
                Some(VertexAttributeValues::Float32x4(values)) => Some(values.clone()),
                _ => None,
            };
            checks.push((
                normals.is_some(),
                format!("NORMAL attribute present: {}", normals.is_some()),
            ));
            checks.push((
                uvs.is_some(),
                format!("TEXCOORD_0 attribute present: {}", uvs.is_some()),
            ));
            if let Some(uvs) = &uvs {
                let in_range = uvs.iter().all(|uv| {
                    uv[0] >= -1e-4 && uv[0] <= 1.0 + 1e-4 && uv[1] >= -1e-4 && uv[1] <= 1.0 + 1e-4
                });
                checks.push((
                    in_range,
                    format!("UVs inside 0..=1: {in_range} ({} values)", uvs.len()),
                ));
            }
            match (&tangents, &normals) {
                (Some(tangents), Some(normals)) => {
                    let count_ok = tangents.len() == vertex_count && normals.len() == vertex_count;
                    let unit_ok = tangents.iter().all(|tangent| {
                        let length = (tangent[0] * tangent[0]
                            + tangent[1] * tangent[1]
                            + tangent[2] * tangent[2])
                            .sqrt();
                        (length - 1.0).abs() <= 1e-3
                    });
                    let w_ok = tangents
                        .iter()
                        .all(|tangent| (tangent[3].abs() - 1.0).abs() <= 1e-3);
                    let perpendicular_ok = tangents
                        .iter()
                        .zip(normals.iter())
                        .all(|(t, n)| (t[0] * n[0] + t[1] * n[1] + t[2] * n[2]).abs() <= 1e-3);
                    checks.push((
                        count_ok,
                        format!(
                            "tangent count {} matches vertex count {vertex_count}",
                            tangents.len()
                        ),
                    ));
                    checks.push((unit_ok, "tangents have unit length".to_string()));
                    checks.push((w_ok, "tangent w is +1 or -1".to_string()));
                    checks.push((
                        perpendicular_ok,
                        "tangents are perpendicular to normals".to_string(),
                    ));
                }
                _ => checks.push((
                    false,
                    "TANGENT attribute present and matches NORMAL".to_string(),
                )),
            }

            if let Some(material_handle) = &primitive.material {
                let material = assets.gltf_materials.get(material_handle).unwrap();
                checks.push((
                    material.base_color_texture.is_some()
                        && material.metallic_roughness_texture.is_some()
                        && material.normal_map_texture.is_some(),
                    format!(
                        "GltfMaterial textures: base={} metallic_roughness={} normal={}",
                        material.base_color_texture.is_some(),
                        material.metallic_roughness_texture.is_some(),
                        material.normal_map_texture.is_some()
                    ),
                ));
                check_texture(
                    "base_color",
                    material.base_color_texture.as_ref(),
                    &assets.images,
                    TextureFormat::Rgba8UnormSrgb,
                    &mut checks,
                );
                check_texture(
                    "metallic_roughness",
                    material.metallic_roughness_texture.as_ref(),
                    &assets.images,
                    TextureFormat::Rgba8Unorm,
                    &mut checks,
                );
                check_texture(
                    "normal",
                    material.normal_map_texture.as_ref(),
                    &assets.images,
                    TextureFormat::Rgba8Unorm,
                    &mut checks,
                );

                if let (Some(normals), Some(uvs)) = (&normals, &uvs) {
                    let face_uvs = face_uv_centers(normals, uvs);
                    check_texture_pixels(material, &assets.images, &face_uvs, &mut checks);
                }
            } else {
                checks.push((false, "primitive has no material".to_string()));
            }
        }
    }

    let mut scene_material_count = 0usize;
    for material_handle in scene.materials.iter() {
        if let Some(material) = assets.std_materials.get(&material_handle.0) {
            scene_material_count += 1;
            checks.push((
                material.base_color_texture.is_some()
                    && material.metallic_roughness_texture.is_some()
                    && material.normal_map_texture.is_some(),
                format!(
                    "scene StandardMaterial textures: base={} metallic_roughness={} normal={}",
                    material.base_color_texture.is_some(),
                    material.metallic_roughness_texture.is_some(),
                    material.normal_map_texture.is_some()
                ),
            ));
            check_texture(
                "scene base_color",
                material.base_color_texture.as_ref(),
                &assets.images,
                TextureFormat::Rgba8UnormSrgb,
                &mut checks,
            );
            check_texture(
                "scene metallic_roughness",
                material.metallic_roughness_texture.as_ref(),
                &assets.images,
                TextureFormat::Rgba8Unorm,
                &mut checks,
            );
            check_texture(
                "scene normal",
                material.normal_map_texture.as_ref(),
                &assets.images,
                TextureFormat::Rgba8Unorm,
                &mut checks,
            );
        }
    }
    checks.push((
        scene_material_count == 1,
        format!("scene has 1 StandardMaterial (found {scene_material_count})"),
    ));

    for (ok, message) in checks {
        state.record(ok, message);
    }
    state.inspected = true;
    state.shot_at = Some(state.frame + 120);
    println!(
        "[bevy-glb-check] inspection done at frame {}; render at frame {}",
        state.frame,
        state.frame + 120
    );
}

fn render_tick(
    mut state: ResMut<Check>,
    config: Res<CheckConfig>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    if state.finished {
        return;
    }
    state.frame += 1;
    if state.started.elapsed().as_secs() > TIMEOUT_SECS {
        eprintln!("[bevy-glb-check] TIMEOUT at frame {}", state.frame);
        state.record(false, "timed out waiting for render".to_string());
        finish(&mut state, &mut exit);
        return;
    }
    if !state.inspected {
        return;
    }
    if !state.shot_requested {
        if let Some(shot_at) = state.shot_at
            && state.frame >= shot_at
        {
            commands
                .spawn(Screenshot::image(state.image.clone()))
                .observe(save_to_disk(config.png_path.clone()));
            state.shot_requested = true;
            println!("[bevy-glb-check] render requested at frame {}", state.frame);
        }
        return;
    }
    if config.png_path.exists() {
        match check_render(&config.png_path) {
            Ok(checks) => {
                for (ok, message) in checks {
                    state.record(ok, message);
                }
            }
            Err(error) => state.record(false, format!("render check failed: {error}")),
        }
        finish(&mut state, &mut exit);
    }
}

fn finish(state: &mut Check, exit: &mut MessageWriter<AppExit>) {
    state.finished = true;
    if state.failures.is_empty() {
        println!("[bevy-glb-check] PASS ({} checks)", state.checks);
        exit.write(AppExit::Success);
    } else {
        println!(
            "[bevy-glb-check] FAIL ({} of {} checks failed)",
            state.failures.len(),
            state.checks
        );
        for failure in &state.failures {
            println!("[bevy-glb-check]   - {failure}");
        }
        exit.write(AppExit::error());
    }
}

fn check_texture(
    label: &str,
    handle: Option<&Handle<Image>>,
    images: &Assets<Image>,
    expected_format: TextureFormat,
    checks: &mut Vec<(bool, String)>,
) {
    match handle {
        Some(handle) => match images.get(handle) {
            Some(image) => {
                let size_ok =
                    image.width() == EXPECTED_TEXTURE && image.height() == EXPECTED_TEXTURE;
                let format = image.texture_descriptor.format;
                let format_ok = format == expected_format;
                checks.push((
                    size_ok && format_ok,
                    format!(
                        "texture {label}: {}x{} {format:?}",
                        image.width(),
                        image.height()
                    ),
                ));
            }
            None => checks.push((false, format!("texture {label}: image not loaded"))),
        },
        None => checks.push((false, format!("texture {label}: missing"))),
    }
}

fn check_texture_pixels(
    material: &GltfMaterial,
    images: &Assets<Image>,
    face_uvs: &BTreeMap<[i32; 3], [f32; 2]>,
    checks: &mut Vec<(bool, String)>,
) {
    if let Some(handle) = &material.base_color_texture
        && let Some(image) = images.get(handle)
    {
        let mut mismatches = Vec::new();
        for (normal, expected, _) in FACE_COLORS {
            match face_uvs.get(&normal).and_then(|uv| sample_rgba(image, *uv)) {
                Some(pixel) if close_rgb(pixel, expected, 2) => {}
                Some(pixel) => mismatches.push(format!(
                    "{normal:?} got {:?} expected {expected:?}",
                    &pixel[..3]
                )),
                None => mismatches.push(format!("{normal:?} missing UV or pixel")),
            }
        }
        checks.push((
            mismatches.is_empty(),
            if mismatches.is_empty() {
                "base colour texture matches all 6 face centres".to_string()
            } else {
                format!("base colour texture mismatches: {}", mismatches.join("; "))
            },
        ));
    }
    if let Some(handle) = &material.metallic_roughness_texture
        && let Some(image) = images.get(handle)
    {
        let mut mismatches = Vec::new();
        for (normal, _, _) in FACE_COLORS {
            let expected = expected_mr_bytes(normal);
            match face_uvs.get(&normal).and_then(|uv| sample_rgba(image, *uv)) {
                Some(pixel) if close_rgb(pixel, expected, 2) => {}
                Some(pixel) => mismatches.push(format!(
                    "{normal:?} got {:?} expected {expected:?}",
                    &pixel[..3]
                )),
                None => mismatches.push(format!("{normal:?} missing UV or pixel")),
            }
        }
        checks.push((
            mismatches.is_empty(),
            if mismatches.is_empty() {
                "metallic-roughness texture matches all 6 face centres (front roughness 0.25, right metalness 0.85)".to_string()
            } else {
                format!(
                    "metallic-roughness texture mismatches: {}",
                    mismatches.join("; ")
                )
            },
        ));
    }
    if let Some(handle) = &material.normal_map_texture
        && let Some(image) = images.get(handle)
    {
        let mut mismatches = Vec::new();
        for (normal, _, _) in FACE_COLORS {
            match face_uvs.get(&normal).and_then(|uv| sample_rgba(image, *uv)) {
                Some(pixel) if close_rgb(pixel, [128, 128, 255], 2) => {}
                Some(pixel) => mismatches.push(format!(
                    "{normal:?} got {:?} expected [128, 128, 255]",
                    &pixel[..3]
                )),
                None => mismatches.push(format!("{normal:?} missing UV or pixel")),
            }
        }
        checks.push((
            mismatches.is_empty(),
            if mismatches.is_empty() {
                "normal texture is flat at all 6 face centres".to_string()
            } else {
                format!("normal texture mismatches: {}", mismatches.join("; "))
            },
        ));
    }
}

fn face_uv_centers(normals: &[[f32; 3]], uvs: &[[f32; 2]]) -> BTreeMap<[i32; 3], [f32; 2]> {
    let mut sums: BTreeMap<[i32; 3], ([f32; 2], usize)> = BTreeMap::new();
    for (normal, uv) in normals.iter().zip(uvs.iter()) {
        let key = [
            normal[0].round() as i32,
            normal[1].round() as i32,
            normal[2].round() as i32,
        ];
        let entry = sums.entry(key).or_insert(([0.0, 0.0], 0));
        entry.0[0] += uv[0];
        entry.0[1] += uv[1];
        entry.1 += 1;
    }
    sums.into_iter()
        .map(|(key, (sum, count))| (key, [sum[0] / count as f32, sum[1] / count as f32]))
        .collect()
}

fn sample_rgba(image: &Image, uv: [f32; 2]) -> Option<[u8; 4]> {
    let data = image.data.as_ref()?;
    let width = image.width();
    let height = image.height();
    if width == 0 || height == 0 {
        return None;
    }
    let x = ((uv[0].clamp(0.0, 0.999_999) * width as f32) as u32).min(width - 1);
    let y = ((uv[1].clamp(0.0, 0.999_999) * height as f32) as u32).min(height - 1);
    let index = ((y * width + x) * 4) as usize;
    data.get(index..index + 4).map(|p| [p[0], p[1], p[2], p[3]])
}

fn close_rgb(pixel: [u8; 4], expected: [u8; 3], tolerance: u8) -> bool {
    (0..3).all(|i| pixel[i].abs_diff(expected[i]) <= tolerance)
}
