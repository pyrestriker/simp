//! Compare headless Bevy WESL renders of the exported example with the WGSL
//! card reference at the same directions.

use std::path::Path;
use std::process::Command;

use glam::Vec3;
use image::RgbaImage;
use simp_render::card::{CARD_CHECK_SIZE, CardRenderer, CardView, request_device};
use simp_tools::card_check::{CARD_HIGH_DIFF, CARD_HIGH_FRACTION_LIMIT, CARD_MEAN_LIMIT};

use crate::{load_exported_card, prepare_example};

/// Summary numbers from a passing run.
pub struct Report {
    pub views: usize,
    pub worst_mean: f64,
    pub worst_high_fraction: f64,
}

/// Export checks, example build, and per-direction Bevy vs WGSL comparison.
pub fn run(card_dir: &Path, example_dir: &Path, render_dir: &Path) -> Result<Report, String> {
    let (example_dir, binary) = prepare_example(card_dir, example_dir)?;
    let (card, directions) = load_exported_card(card_dir)?;
    let (device, queue) = request_device()?;
    let renderer = CardRenderer::new(&device);
    let textures = renderer.upload_card(&device, &queue, &card);
    let size = [CARD_CHECK_SIZE; 2];

    let mut worst_mean = 0.0f64;
    let mut worst_high_fraction = 0.0f64;
    let mut failures = Vec::new();
    for (index, entry) in directions.iter().enumerate() {
        let dir = Vec3::from_array(entry.direction);
        let name = format!(
            "view-{index:02}-az{:.1}-el{:.1}.png",
            entry.azimuth_deg, entry.elevation_deg
        );
        let png = render_dir.join(&name);
        let _ = std::fs::remove_file(&png);
        let output = Command::new(&binary)
            .arg("--check")
            .arg(&png)
            .arg(format!("{}", entry.azimuth_deg))
            .arg(format!("{}", entry.elevation_deg))
            .current_dir(&example_dir)
            .env("CARGO_MANIFEST_DIR", &example_dir)
            .env_remove("BEVY_ASSET_ROOT")
            .output()
            .map_err(|error| format!("cannot run exported example: {error}"))?;
        let logs = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        if !output.status.success() {
            failures.push(format!(
                "angle {index} (az {:.1}, el {:.1}): example exited with {}:\n{}",
                entry.azimuth_deg,
                entry.elevation_deg,
                output.status,
                logs.trim()
            ));
            continue;
        }
        let bevy = match std::fs::read(&png) {
            Ok(bytes) if !bytes.is_empty() => {
                match image::load_from_memory(&bytes).map(|image| image.to_rgba8()) {
                    Ok(image) => image,
                    Err(error) => {
                        failures.push(format!("angle {index}: bad Bevy PNG {name}: {error}"));
                        continue;
                    }
                }
            }
            Ok(_) => {
                failures.push(format!("angle {index}: Bevy render {name} is empty"));
                continue;
            }
            Err(error) => {
                failures.push(format!("angle {index}: no Bevy render {name}: {error}"));
                continue;
            }
        };
        if bevy.dimensions() != (CARD_CHECK_SIZE, CARD_CHECK_SIZE) {
            failures.push(format!(
                "angle {index}: Bevy render is {}x{}, expected {CARD_CHECK_SIZE}x{CARD_CHECK_SIZE}",
                bevy.width(),
                bevy.height()
            ));
            continue;
        }
        let wgsl = renderer.draw_card(&device, &queue, &textures, &card, &CardView::new(dir), size);
        let (mean, high_fraction, bevy_pixels, wgsl_pixels) = compare(&bevy, &wgsl);
        worst_mean = worst_mean.max(mean);
        worst_high_fraction = worst_high_fraction.max(high_fraction);
        let ok = mean < CARD_MEAN_LIMIT
            && high_fraction < CARD_HIGH_FRACTION_LIMIT
            && bevy_pixels > 0
            && wgsl_pixels > 0;
        let line = format!(
            "angle {index:02} az {:>5.1} el {:>5.1}: mean {mean:.3}/255, high {:.3}%, pixels Bevy {bevy_pixels} / WGSL {wgsl_pixels}",
            entry.azimuth_deg,
            entry.elevation_deg,
            high_fraction * 100.0
        );
        if ok {
            println!("[bevy-impostor-check] ok   {line}");
        } else {
            failures.push(format!("{line}\nbevy output:\n{}", logs.trim()));
        }
    }
    if failures.is_empty() {
        Ok(Report {
            views: directions.len(),
            worst_mean,
            worst_high_fraction,
        })
    } else {
        Err(failures.join("\n"))
    }
}

fn compare(bevy: &RgbaImage, wgsl_rgba: &[u8]) -> (f64, f64, usize, usize) {
    let mut total = 0.0f64;
    let mut channels = 0usize;
    let mut high = 0usize;
    let mut pixels = 0usize;
    let mut bevy_pixels = 0usize;
    let mut wgsl_pixels = 0usize;
    for (position, pixel) in bevy.pixels().enumerate() {
        let offset = position * 4;
        let alpha = wgsl_rgba[offset + 3];
        let expected = if alpha > 127 {
            wgsl_pixels += 1;
            [
                wgsl_rgba[offset],
                wgsl_rgba[offset + 1],
                wgsl_rgba[offset + 2],
            ]
        } else {
            [0, 0, 0]
        };
        let actual = [pixel[0], pixel[1], pixel[2]];
        if actual != [0, 0, 0] {
            bevy_pixels += 1;
        }
        let mut worst = 0i32;
        for channel in 0..3 {
            let diff = (actual[channel] as i32 - expected[channel] as i32).abs();
            total += diff as f64;
            channels += 1;
            worst = worst.max(diff);
        }
        if worst > CARD_HIGH_DIFF {
            high += 1;
        }
        pixels += 1;
    }
    if pixels == 0 {
        return (f64::INFINITY, 1.0, bevy_pixels, wgsl_pixels);
    }
    (
        total / channels.max(1) as f64,
        high as f64 / pixels as f64,
        bevy_pixels,
        wgsl_pixels,
    )
}
