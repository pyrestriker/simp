//! Bevy 0.20 imposter card example, written by SIMP (`io.export_impostor`).
//!
//! Run it from this folder:
//!
//! ```sh
//! cargo run --release
//! ```
//!
//! Render one 256 x 256 view headlessly to a PNG (for shader checks):
//!
//! ```sh
//! cargo run --release -- --check view.png 45 22.5
//! ```
//!
//! The card is one quad with two triangles. `impostor.wesl` turns it to face
//! the camera, samples `albedo.png` and `normal_depth.png`, blends the nearest
//! views, shifts the sample by depth, relights it with the baked normal and
//! cuts alpha at 0.5. Change `LIGHT_DIR` (or rotate the light) to see it
//! relight without a grey wash.

use bevy::app::{AppExit, ScheduleRunnerPlugin};
use bevy::camera::{RenderTarget, ScalingMode};
use bevy::image::ImageLoaderSettings;
use bevy::prelude::*;
use bevy::reflect::TypePath;
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use bevy::render::render_resource::{AsBindGroup, ShaderType, TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::render::view::{DebandDither, Tonemapping};
use bevy::shader::ShaderRef;
use bevy::window::{ExitCondition, WindowPlugin};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SHADER_PATH: &str = "impostor/impostor.wesl";
const ALBEDO_PATH: &str = "impostor/albedo.png";
const NORMAL_DEPTH_PATH: &str = "impostor/normal_depth.png";
const CHECK_SIZE: u32 = 256;
const CHECK_FRAMES: u32 = 100;
const CHECK_TIMEOUT_SECS: u64 = 60;

// Values written by the exporter from `impostor.json`.
const CENTER: [f32; 3] = [@CENTER_X@, @CENTER_Y@, @CENTER_Z@];
const RADIUS: f32 = @RADIUS@;
const VIEWS_X: f32 = @VIEWS_X@;
const VIEWS_Y: f32 = @VIEWS_Y@;
const CELL: f32 = @CELL@;
const FLAGS: f32 = @FLAGS@;
const PARALLAX_MAX: f32 = @PARALLAX_MAX@;
const AMBIENT: f32 = @AMBIENT@;
const DIFFUSE: f32 = @DIFFUSE@;
const SPECULAR: f32 = @SPECULAR@;
const LIGHT_DIR: [f32; 3] = [@LIGHT_X@, @LIGHT_Y@, @LIGHT_Z@];

#[derive(Clone, Copy, Debug, ShaderType)]
struct ImpostorParams {
    center_radius: Vec4,
    grid: Vec4,
    light: Vec4,
    shade: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct ImpostorMaterial {
    #[uniform(0)]
    params: ImpostorParams,
    #[texture(1)]
    #[sampler(2)]
    albedo: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    normal_depth: Handle<Image>,
}

impl Material for ImpostorMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER_PATH.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER_PATH.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Mask(0.5)
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--check") {
        match parse_check_args(&args[1..]) {
            Ok((png, azimuth, elevation)) => {
                if !matches!(run_check(png, azimuth, elevation), AppExit::Success) {
                    std::process::exit(1);
                }
            }
            Err(message) => {
                eprintln!("bevy_impostor: {message}");
                std::process::exit(2);
            }
        }
        return;
    }
    App::new()
        .add_plugins((
            DefaultPlugins,
            MaterialPlugin::<ImpostorMaterial>::default(),
        ))
        .insert_resource(ClearColor(Color::srgb(0.09, 0.10, 0.12)))
        .add_systems(Startup, setup)
        .add_systems(Update, orbit_camera)
        .run();
}

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ImpostorMaterial>>,
) {
    let center = Vec3::from_array(CENTER);
    commands.spawn((
        Camera3d::default(),
        Tonemapping::None,
        Transform::from_xyz(center.x, center.y + RADIUS * 0.6, center.z + RADIUS * 4.0)
            .looking_at(center, Vec3::Y),
    ));

    let albedo: Handle<Image> = asset_server.load(ALBEDO_PATH);
    // Normals and depth are data, not colour: load them without sRGB decode.
    let normal_depth: Handle<Image> = asset_server
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| settings.is_srgb = false)
        .load(NORMAL_DEPTH_PATH);

    spawn_card(
        &mut commands,
        &mut meshes,
        &mut materials,
        albedo,
        normal_depth,
    );
}

/// Spawn the card: one 2 x 2 quad (2 triangles) at the bounding sphere centre.
/// The shader reads `CENTER` and `RADIUS` from `ImpostorParams`, so the quad
/// face direction does not matter.
fn spawn_card(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ImpostorMaterial>,
    albedo: Handle<Image>,
    normal_depth: Handle<Image>,
) {
    commands.spawn((
        Mesh3d(meshes.add(Rectangle::new(2.0, 2.0))),
        MeshMaterial3d(materials.add(ImpostorMaterial {
            params: ImpostorParams {
                center_radius: Vec4::new(CENTER[0], CENTER[1], CENTER[2], RADIUS),
                grid: Vec4::new(VIEWS_X, VIEWS_Y, CELL, FLAGS),
                light: Vec4::new(LIGHT_DIR[0], LIGHT_DIR[1], LIGHT_DIR[2], 1.0),
                shade: Vec4::new(PARALLAX_MAX, AMBIENT, DIFFUSE, SPECULAR),
            },
            albedo,
            normal_depth,
        })),
    ));
}

/// Slowly turn the camera around the card so view blending and parallax show.
fn orbit_camera(time: Res<Time>, mut cameras: Query<&mut Transform, With<Camera3d>>) {
    let center = Vec3::from_array(CENTER);
    for mut transform in &mut cameras {
        let angle = time.elapsed_secs() * 0.45;
        let radius = RADIUS * 4.0;
        let height = RADIUS * 1.1;
        transform.translation =
            center + Vec3::new(angle.sin() * radius, height, angle.cos() * radius);
        transform.look_at(center, Vec3::Y);
    }
}

#[derive(Resource)]
struct CheckArgs {
    png: PathBuf,
    azimuth_deg: f32,
    elevation_deg: f32,
}

#[derive(Resource)]
struct CheckConfig {
    image: Handle<Image>,
    png: PathBuf,
    shader: Handle<Shader>,
    captured: Arc<Mutex<Option<Result<(), String>>>>,
}

#[derive(Resource)]
struct CheckState {
    frame: u32,
    started: Instant,
    shot: bool,
    done: bool,
}

fn parse_check_args(args: &[String]) -> Result<(PathBuf, f32, f32), String> {
    let png = args
        .first()
        .ok_or("usage: bevy_impostor --check <out.png> [azimuth_deg] [elevation_deg]")?;
    let angle = |name: &str, value: Option<&String>| -> Result<f32, String> {
        let Some(value) = value else {
            return Ok(0.0);
        };
        let parsed: f32 = value
            .parse()
            .map_err(|_| format!("bad {name} angle: {value}"))?;
        if !parsed.is_finite() {
            return Err(format!("bad {name} angle: {value}"));
        }
        Ok(parsed)
    };
    let azimuth = angle("azimuth", args.get(1))?;
    let elevation = angle("elevation", args.get(2))?;
    Ok((PathBuf::from(png), azimuth, elevation))
}

/// Headless Bevy render of one card view, used to validate the WESL shader
/// outside the WGSL card check. The image is rendered through `--check` like
/// the normal example, with an orthographic camera and no extra lights.
fn run_check(png: PathBuf, azimuth_deg: f32, elevation_deg: f32) -> AppExit {
    let _ = std::fs::remove_file(&png);
    if let Some(parent) = png.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(parent);
    }
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .disable::<PipelinedRenderingPlugin>(),
        )
        .add_plugins((
            MaterialPlugin::<ImpostorMaterial>::default(),
            ScheduleRunnerPlugin::run_loop(Duration::from_millis(16)),
        ))
        .insert_resource(ClearColor(Color::srgb(0.0, 0.0, 0.0)))
        .insert_resource(CheckArgs {
            png,
            azimuth_deg,
            elevation_deg,
        })
        .add_systems(Startup, setup_check)
        .add_systems(Update, check_tick)
        .run()
}

fn setup_check(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    args: Res<CheckArgs>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ImpostorMaterial>>,
) {
    let mut image =
        Image::new_target_texture(CHECK_SIZE, CHECK_SIZE, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let image = images.add(image);
    let azimuth = args.azimuth_deg.to_radians();
    let elevation = args.elevation_deg.to_radians();
    let dir = Vec3::new(
        elevation.cos() * azimuth.sin(),
        elevation.sin(),
        elevation.cos() * azimuth.cos(),
    )
    .normalize();
    let center = Vec3::from_array(CENTER);
    let radius = RADIUS;
    let up = if dir.y.abs() > 0.999 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    commands.spawn((
        Camera3d::default(),
        RenderTarget::Image(image.clone().into()),
        Tonemapping::None,
        DebandDither::Disabled,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::Fixed {
                width: 2.0 * radius,
                height: 2.0 * radius,
            },
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_translation(center + dir * (radius * 4.0)).looking_at(center, up),
    ));
    let albedo: Handle<Image> = asset_server.load(ALBEDO_PATH);
    let normal_depth: Handle<Image> = asset_server
        .load_builder()
        .with_settings(|settings: &mut ImageLoaderSettings| settings.is_srgb = false)
        .load(NORMAL_DEPTH_PATH);
    let shader: Handle<Shader> = asset_server.load(SHADER_PATH);
    spawn_card(
        &mut commands,
        &mut meshes,
        &mut materials,
        albedo,
        normal_depth,
    );
    commands.insert_resource(CheckConfig {
        image,
        png: args.png.clone(),
        shader,
        captured: Arc::new(Mutex::new(None)),
    });
    commands.insert_resource(CheckState {
        frame: 0,
        started: Instant::now(),
        shot: false,
        done: false,
    });
}

fn check_tick(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    config: Res<CheckConfig>,
    mut state: ResMut<CheckState>,
    mut exit: MessageWriter<AppExit>,
) {
    if state.done {
        return;
    }
    state.frame += 1;
    if asset_server.load_state(&config.shader).is_failed() {
        eprintln!("bevy_impostor: shader failed to load: {SHADER_PATH}");
        state.done = true;
        exit.write(AppExit::error());
        return;
    }
    if state.started.elapsed().as_secs() > CHECK_TIMEOUT_SECS {
        eprintln!("bevy_impostor: timed out waiting for the headless render");
        state.done = true;
        exit.write(AppExit::error());
        return;
    }
    if !state.shot && state.frame >= CHECK_FRAMES {
        let captured = config.captured.clone();
        commands
            .spawn(Screenshot::image(config.image.clone()))
            .observe(save_to_disk(config.png.clone()))
            .observe(move |screenshot: On<ScreenshotCaptured>| {
                let result = check_captured(&screenshot.image);
                if let Ok(mut slot) = captured.lock() {
                    *slot = Some(result);
                }
            });
        state.shot = true;
        return;
    }
    if state.shot {
        let captured = config.captured.lock().ok().and_then(|slot| slot.clone());
        let saved = config
            .png
            .metadata()
            .map(|meta| meta.len() > 0)
            .unwrap_or(false);
        let Some(result) = captured else {
            return;
        };
        if result.is_ok() && !saved {
            return;
        }
        state.done = true;
        match result {
            Ok(()) => {
                println!("wrote {}", config.png.display());
                exit.write(AppExit::Success);
            }
            Err(message) => {
                eprintln!("bevy_impostor: {message}");
                exit.write(AppExit::error());
            }
        }
    }
}

/// A blank capture means the shader pipeline failed; report that instead of
/// treating a saved screenshot as a valid check view.
fn check_captured(image: &Image) -> Result<(), String> {
    if image.width() != CHECK_SIZE || image.height() != CHECK_SIZE {
        return Err(format!(
            "capture is {} x {}, expected {CHECK_SIZE} x {CHECK_SIZE}",
            image.width(),
            image.height()
        ));
    }
    let expected = (CHECK_SIZE * CHECK_SIZE * 4) as usize;
    let Some(data) = image.data.as_deref() else {
        return Err("capture has no pixel data".to_string());
    };
    if data.len() != expected {
        return Err(format!(
            "capture has {} bytes, expected {expected}",
            data.len()
        ));
    }
    let foreground = data
        .chunks_exact(4)
        .filter(|pixel| pixel[0] != 0 || pixel[1] != 0 || pixel[2] != 0)
        .count();
    if foreground < 16 {
        return Err("capture is blank (shader compilation may have failed)".to_string());
    }
    Ok(())
}
