//! Headless Bevy 0.20 check for the exported imposter card WESL shader.
//!
//! Builds the recipe 07 mushroom card with `io.export_impostor`, compiles the
//! exported `bevy_impostor` example, runs its headless `--check` mode in Bevy
//! 0.20.1 for every card check direction, and compares each render with the
//! shipped WGSL card shader at the same gate as `simp check --card`. Run it
//! with `tools/bevy_impostor_check/run.sh`.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use serde_json::Value;
use simp_core::card::{
    CardBake, CardDirection, Coverage, IMPOSTOR_WESL, check_direction_list, verify_export,
};

mod args;
mod check;

fn main() -> ExitCode {
    let args = match args::parse() {
        Ok(args) => args,
        Err(message) => {
            eprintln!("bevy-impostor-check: {message}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(card) = &args.card
        && !card.is_dir()
    {
        eprintln!(
            "bevy-impostor-check: card folder not found: {}",
            card.display()
        );
        return ExitCode::FAILURE;
    }
    if let Some(png_dir) = &args.png_dir {
        if png_dir.is_file() {
            eprintln!(
                "bevy-impostor-check: PNG path is a file: {}",
                png_dir.display()
            );
            return ExitCode::FAILURE;
        }
        if let Err(error) = std::fs::create_dir_all(png_dir) {
            eprintln!(
                "bevy-impostor-check: cannot create {}: {error}",
                png_dir.display()
            );
            return ExitCode::FAILURE;
        }
    }

    let mut temp_dir = None;
    let card_dir = match &args.card {
        Some(card) => card.clone(),
        None => {
            let dir = std::env::temp_dir()
                .join(format!("simp-bevy-impostor-check-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            if let Err(error) = std::fs::create_dir_all(&dir) {
                eprintln!(
                    "bevy-impostor-check: cannot create {}: {error}",
                    dir.display()
                );
                return ExitCode::FAILURE;
            }
            let card = dir.join("card");
            if let Err(error) = export_fixture(&card) {
                eprintln!("bevy-impostor-check: cannot build card fixture: {error}");
                let _ = std::fs::remove_dir_all(&dir);
                return ExitCode::FAILURE;
            }
            temp_dir = Some(dir);
            card
        }
    };

    let render_dir = args.png_dir.clone().unwrap_or_else(|| {
        temp_dir
            .as_ref()
            .map(|dir| dir.join("renders"))
            .unwrap_or_else(|| {
                std::env::temp_dir().join(format!(
                    "simp-bevy-impostor-check-renders-{}",
                    std::process::id()
                ))
            })
    });
    if let Err(error) = std::fs::create_dir_all(&render_dir) {
        eprintln!(
            "bevy-impostor-check: cannot create {}: {error}",
            render_dir.display()
        );
        return ExitCode::FAILURE;
    }

    let mut build_copy = None;
    let example_dir = if args.card.is_some() {
        let dir = std::env::temp_dir().join(format!(
            "simp-bevy-impostor-check-example-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let copy = dir.join("bevy_impostor");
        if let Err(error) = copy_dir(&card_dir.join("bevy_impostor"), &copy) {
            eprintln!("bevy-impostor-check: cannot copy example: {error}");
            if let Some(dir) = temp_dir {
                let _ = std::fs::remove_dir_all(dir);
            }
            return ExitCode::FAILURE;
        }
        build_copy = Some(dir);
        copy
    } else {
        card_dir.join("bevy_impostor")
    };

    let result = check::run(&card_dir, &example_dir, &render_dir);
    if let Some(dir) = &build_copy {
        let _ = std::fs::remove_dir_all(dir);
    }
    let passed = match result {
        Ok(report) => {
            println!(
                "[bevy-impostor-check] PASS ({} views, worst mean {:.3}/255, worst high {:.3}%)",
                report.views,
                report.worst_mean,
                report.worst_high_fraction * 100.0
            );
            true
        }
        Err(error) => {
            eprintln!("[bevy-impostor-check] FAIL: {error}");
            false
        }
    };

    if passed {
        if args.png_dir.is_none() {
            let _ = std::fs::remove_dir_all(&render_dir);
        }
        if let Some(dir) = temp_dir {
            let _ = std::fs::remove_dir_all(dir);
        }
        ExitCode::SUCCESS
    } else {
        if !render_dir.exists() {
            let _ = std::fs::create_dir_all(&render_dir);
        }
        eprintln!(
            "[bevy-impostor-check] renders kept at {}",
            render_dir.display()
        );
        if let Some(dir) = temp_dir {
            eprintln!(
                "[bevy-impostor-check] exported card kept at {}",
                dir.display()
            );
        }
        ExitCode::FAILURE
    }
}

/// Copy a folder recursively, for building an existing `--card` export without
/// writing a lock file or target folder into it.
fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to)
        .map_err(|error| format!("cannot create {}: {error}", to.display()))?;
    let entries = std::fs::read_dir(from)
        .map_err(|error| format!("cannot read {}: {error}", from.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read {}: {error}", from.display()))?;
        let file_type = entry
            .file_type()
            .map_err(|error| format!("cannot inspect {}: {error}", entry.path().display()))?;
        let destination = to.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir(&entry.path(), &destination)?;
        } else if file_type.is_file() {
            std::fs::copy(entry.path(), &destination).map_err(|error| {
                format!(
                    "cannot copy {} to {}: {error}",
                    entry.path().display(),
                    destination.display()
                )
            })?;
        }
    }
    Ok(())
}

/// Export the recipe 07 mushroom card with the command registry, matching the
/// documented 4x2 card example.
fn export_fixture(card_dir: &Path) -> Result<(), String> {
    let mut doc = simp_tools::Document::default();
    simp_tools::run_json(
        &mut doc,
        &serde_json::json!({
            "id": "mesh.generate",
            "kind": "mushroom",
            "seed": 7,
            "size": 1.0,
            "poly": "low"
        }),
    )?;
    simp_tools::run_json(
        &mut doc,
        &serde_json::json!({
            "id": "io.export_impostor",
            "path": card_dir.to_string_lossy(),
            "views": "4x2",
            "cell": 128,
            "coverage": "hemi",
            "shader": "bevy",
            "confirm_loss": true
        }),
    )?;
    Ok(())
}

/// Check the exported card folder and compile its example. Returns the example
/// folder and the built example binary.
pub fn prepare_example(card_dir: &Path, example_dir: &Path) -> Result<(PathBuf, PathBuf), String> {
    let report = verify_export(card_dir)?;
    if !report.ok {
        return Err(format!(
            "export check failed: {}",
            report.problems.join("; ")
        ));
    }
    let root_wesl = std::fs::read(card_dir.join("impostor.wesl"))
        .map_err(|error| format!("cannot read impostor.wesl: {error}"))?;
    if root_wesl != IMPOSTOR_WESL.as_bytes() {
        return Err("impostor.wesl does not match the shipped WESL shader".to_string());
    }
    let example_wesl = std::fs::read(example_dir.join("assets/impostor/impostor.wesl"))
        .map_err(|error| format!("cannot read example impostor.wesl: {error}"))?;
    if example_wesl != IMPOSTOR_WESL.as_bytes() {
        return Err(
            "bevy_impostor/assets/impostor/impostor.wesl does not match the shipped WESL shader"
                .to_string(),
        );
    }

    println!(
        "[bevy-impostor-check] building exported example at {}",
        example_dir.display()
    );
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let target_dir = match std::env::var_os("CARGO_TARGET_DIR") {
        Some(dir) => {
            let dir = PathBuf::from(dir);
            if dir.is_absolute() {
                dir
            } else {
                std::env::current_dir()
                    .map_err(|error| format!("cannot read current directory: {error}"))?
                    .join(dir)
            }
        }
        None => example_dir.join("target"),
    };
    let manifest = example_dir.join("Cargo.toml");
    let output = Command::new(&cargo)
        .arg("build")
        .arg("--manifest-path")
        .arg(&manifest)
        .current_dir(example_dir)
        .env("CARGO_TARGET_DIR", &target_dir)
        .output()
        .map_err(|error| format!("cannot run cargo: {error}"))?;
    if !output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "cargo build failed for {}:\n{stdout}{stderr}",
            example_dir.display()
        ));
    }
    let binary = target_dir
        .join("debug")
        .join(format!("bevy_impostor{}", std::env::consts::EXE_SUFFIX));
    if !binary.is_file() {
        return Err(format!(
            "exported example binary not found at {}",
            binary.display()
        ));
    }
    Ok((example_dir.to_path_buf(), binary))
}

/// Decode the exported atlases and descriptor into the card the WGSL reference
/// draws. Missing or malformed files are errors.
pub fn load_exported_card(card_dir: &Path) -> Result<(CardBake, Vec<CardDirection>), String> {
    let text = std::fs::read_to_string(card_dir.join("impostor.json"))
        .map_err(|error| format!("cannot read impostor.json: {error}"))?;
    let json: Value =
        serde_json::from_str(&text).map_err(|error| format!("bad card JSON: {error}"))?;
    let number = |value: &Value, key: &str| -> Result<usize, String> {
        value
            .get(key)
            .and_then(Value::as_u64)
            .map(|value| value as usize)
            .ok_or_else(|| format!("impostor.json has no integer {key}"))
    };
    let width = number(&json, "width")?;
    let height = number(&json, "height")?;
    let cell = number(&json, "cell")?;
    let azimuth_views = number(&json, "views_x")?;
    let elevation_views = number(&json, "views_y")?;
    let coverage = match json.get("coverage").and_then(Value::as_str) {
        Some("hemi") => "hemi",
        Some("full") => "full",
        other => return Err(format!("unknown card coverage in JSON: {other:?}")),
    };
    let center = json
        .get("center")
        .and_then(Value::as_array)
        .filter(|values| values.len() == 3)
        .and_then(|values| {
            Some([
                values[0].as_f64()? as f32,
                values[1].as_f64()? as f32,
                values[2].as_f64()? as f32,
            ])
        })
        .ok_or("impostor.json has no 3-value center")?;
    let radius = json
        .get("radius")
        .and_then(Value::as_f64)
        .map(|value| value as f32)
        .ok_or("impostor.json has no radius")?;
    let albedo = decode_png(card_dir.join("albedo.png"))?;
    let normal_depth = decode_png(card_dir.join("normal_depth.png"))?;
    let expected = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or("card atlas size overflows")?;
    if albedo.len() != expected || normal_depth.len() != expected {
        return Err(format!("card atlases do not match {width} x {height} RGBA"));
    }
    let card = CardBake {
        width,
        height,
        cell,
        azimuth_views,
        elevation_views,
        coverage,
        center,
        radius,
        mesh_triangles: 0,
        hair_triangles: 0,
        triangles: 0,
        albedo,
        normal_depth,
        cells: Vec::new(),
    };
    let directions = if json.get("preset").and_then(Value::as_str) == Some("quick") {
        vec![CardDirection {
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            direction: [0.0, 0.0, 1.0],
        }]
    } else {
        let coverage = match coverage {
            "hemi" => Coverage::Hemi,
            "full" => Coverage::Full,
            _ => return Err("unknown card coverage".to_string()),
        };
        check_direction_list(coverage)
    };
    Ok((card, directions))
}

fn decode_png(path: PathBuf) -> Result<Vec<u8>, String> {
    let image = image::open(&path)
        .map_err(|error| format!("cannot open {}: {error}", path.display()))?
        .to_rgba8();
    Ok(image.into_raw())
}
