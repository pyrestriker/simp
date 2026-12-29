//! `simp check --card`: draw the mesh and the imposter card from 16 directions
//! at a fixed size, compare the pixels, and check the card folder on disk.
//!
//! The card is drawn with the shipped `impostor.wgsl` shader by
//! [`simp_render::card`]. The mesh reference uses the same projection and
//! lighting terms. The gate is the one in PLAN.md §11.1: mean difference under
//! 4/255, fewer than 1.5% of pixels differ by more than 32, every cell has
//! coverage, alpha and normal agree, JSON sizes match the PNGs and the
//! parallax shift stays inside its clamp.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use glam::Vec3;
use serde::Serialize;
use simp_core::card::{
    self, CardBake, CardDirection, CardExportCheck, CardSettings, Coverage, PARALLAX_MAX, SHADERS,
    check_direction_list, check_directions, direction_from_angles, gutter_inset, parallax_shift,
};
use simp_core::{Hair, Mesh};
use simp_render::card::{CARD_CHECK_SIZE, CardRenderer, CardView, request_device};

/// Number of directions in the card diff check.
pub const CARD_ANGLE_COUNT: usize = 16;
/// Mean pixel difference limit, in 0..255 levels.
pub const CARD_MEAN_LIMIT: f64 = 4.0;
/// A pixel differs strongly when any colour channel differs by more than this.
pub const CARD_HIGH_DIFF: i32 = 32;
/// Largest allowed fraction of pixels that differ strongly.
pub const CARD_HIGH_FRACTION_LIMIT: f64 = 1.5 / 100.0;

/// One fixed card diff render.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CardAngleReport {
    pub index: usize,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub direction: [f32; 3],
    pub mean_diff: f64,
    pub high_fraction: f64,
    pub card_pixels: usize,
    pub mesh_pixels: usize,
}

/// Result of `simp check --card`. `ok` is true only when every gate passes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CardCheckReport {
    pub ok: bool,
    pub preset: String,
    pub coverage: String,
    pub shader: String,
    pub views_x: usize,
    pub views_y: usize,
    pub cell: usize,
    pub atlas_width: usize,
    pub atlas_height: usize,
    pub render_size: u32,
    pub angles: Vec<CardAngleReport>,
    pub worst_angle: usize,
    pub worst_mean: f64,
    /// Largest high-difference fraction over all checked angles.
    pub worst_high_fraction: f64,
    pub mean_limit: f64,
    pub high_fraction_limit: f64,
    pub high_diff_threshold: i32,
    pub angles_ok: bool,
    pub cells: usize,
    pub cells_with_coverage: usize,
    pub cells_ok: bool,
    pub alpha_normal_agree: bool,
    pub alpha_normal_bad_pixels: usize,
    pub alpha_normal_covered_pixels: usize,
    pub json_png_sizes_ok: bool,
    pub shaders_ok: bool,
    pub example_ok: bool,
    pub export: CardExportCheck,
    pub parallax_ok: bool,
    pub parallax_limit: f32,
    pub parallax_raw_max: f32,
    pub parallax_clamped_max: f32,
    pub problems: Vec<String>,
}

static TEMP_COUNT: AtomicU64 = AtomicU64::new(0);

/// Draw and check an imposter card for `mesh` and `hair`.
///
/// `primary` is the primary shader recorded in `impostor.json` (`bevy` or
/// `wgsl`); both shader files always ship in the exported folder.
pub fn check_card(
    mesh: &Mesh,
    hair: &Hair,
    settings: CardSettings,
    primary: &str,
) -> Result<CardCheckReport, String> {
    settings.validate()?;
    if !SHADERS.contains(&primary) {
        return Err(format!("unknown card shader: {primary} (use bevy or wgsl)"));
    }
    let baked =
        simp_core::bake::bake(mesh, hair).map_err(|problem| format!("cannot bake: {problem}"))?;
    if baked.is_empty() {
        return Err("nothing to check: the mesh and hair are empty".into());
    }
    let card = card::bake(mesh, hair, settings)?;
    let (device, queue) = request_device()?;
    let renderer = CardRenderer::new(&device);
    let textures = renderer.upload_card(&device, &queue, &card);
    let size = [CARD_CHECK_SIZE; 2];

    let mut problems = Vec::new();
    let mut angles = Vec::with_capacity(CARD_ANGLE_COUNT);
    let mut worst_mean = 0.0f64;
    let mut worst_high_fraction = 0.0f64;
    let mut worst_angle = 0usize;
    // A full card is checked from 16 directions. A quick card has one view on
    // purpose, so it is checked from that one direction only.
    let directions: Vec<CardDirection> = if settings.is_quick() {
        vec![CardDirection {
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            direction: [0.0, 0.0, 1.0],
        }]
    } else {
        check_direction_list(settings.coverage)
    };
    let expected_angles = if settings.is_quick() {
        1
    } else {
        CARD_ANGLE_COUNT
    };
    for (index, entry) in directions.into_iter().enumerate() {
        let view = CardView::new(Vec3::from_array(entry.direction));
        let card_px = renderer.draw_card(&device, &queue, &textures, &card, &view, size);
        let mesh_px =
            renderer.draw_reference(&device, &queue, &baked, hair.settings().color, &view, size);
        let mut total = 0.0f64;
        let mut channels = 0usize;
        let mut high = 0usize;
        let mut pixels = 0usize;
        let mut card_pixels = 0usize;
        let mut mesh_pixels = 0usize;
        for (a, b) in card_px
            .as_chunks::<4>()
            .0
            .iter()
            .zip(mesh_px.as_chunks::<4>().0.iter())
        {
            if a[3] > 127 {
                card_pixels += 1;
            }
            if b[3] > 127 {
                mesh_pixels += 1;
            }
            let mut worst = 0i32;
            for channel in 0..3 {
                let diff = (a[channel] as i32 - b[channel] as i32).abs();
                total += diff as f64;
                channels += 1;
                worst = worst.max(diff);
            }
            if worst > CARD_HIGH_DIFF {
                high += 1;
            }
            pixels += 1;
        }
        let mean_diff = total / channels.max(1) as f64;
        let high_fraction = high as f64 / pixels.max(1) as f64;
        angles.push(CardAngleReport {
            index,
            azimuth_deg: entry.azimuth_deg as f64,
            elevation_deg: entry.elevation_deg as f64,
            direction: entry.direction,
            mean_diff,
            high_fraction,
            card_pixels,
            mesh_pixels,
        });
        worst_high_fraction = worst_high_fraction.max(high_fraction);
        if mean_diff > worst_mean {
            worst_mean = mean_diff;
            worst_angle = index;
        }
        if mean_diff >= CARD_MEAN_LIMIT {
            problems.push(format!(
                "angle {index}: mean pixel difference {mean_diff:.2}/255 is not under {CARD_MEAN_LIMIT:.0}/255"
            ));
        }
        if high_fraction >= CARD_HIGH_FRACTION_LIMIT {
            problems.push(format!(
                "angle {index}: {:.2}% of pixels differ by more than {CARD_HIGH_DIFF} (limit {:.1}%)",
                high_fraction * 100.0,
                CARD_HIGH_FRACTION_LIMIT * 100.0
            ));
        }
        if card_pixels == 0 || mesh_pixels == 0 {
            problems.push(format!(
                "angle {index}: the card or the mesh drew no pixels"
            ));
        }
    }
    let angles_ok = angles.len() == expected_angles
        && angles.iter().all(|angle| {
            angle.mean_diff < CARD_MEAN_LIMIT && angle.high_fraction < CARD_HIGH_FRACTION_LIMIT
        });

    let cells = card.cells.len();
    let cells_with_coverage = card.cells.iter().filter(|cell| cell.coverage > 0).count();
    let cells_ok = cells > 0 && cells_with_coverage == cells;
    if !cells_ok {
        problems.push(format!(
            "{cells_with_coverage} of {cells} cells have coverage"
        ));
    }

    let (alpha_normal_agree, bad_pixels, covered_pixels) = check_alpha_normal(&card);
    if !alpha_normal_agree {
        problems.push(format!(
            "alpha and normal disagree at {bad_pixels} of {covered_pixels} covered pixels"
        ));
    }

    let export = verify_export_in_temp(&card, primary)?;
    for problem in &export.problems {
        problems.push(format!("export: {problem}"));
    }

    let (parallax_ok, parallax_raw_max, parallax_clamped_max) =
        check_parallax(&card, settings.coverage);
    if !parallax_ok {
        problems.push(format!(
            "parallax shift {parallax_clamped_max:.3} exceeds the {PARALLAX_MAX:.2} cell clamp"
        ));
    }

    let ok = angles_ok
        && cells_ok
        && alpha_normal_agree
        && export.ok
        && parallax_ok
        && problems.is_empty();
    Ok(CardCheckReport {
        ok,
        preset: card.preset_name().to_string(),
        coverage: card.coverage.to_string(),
        shader: primary.to_string(),
        views_x: card.azimuth_views,
        views_y: card.elevation_views,
        cell: card.cell,
        atlas_width: card.width,
        atlas_height: card.height,
        render_size: CARD_CHECK_SIZE,
        angles,
        worst_angle,
        worst_mean,
        worst_high_fraction,
        mean_limit: CARD_MEAN_LIMIT,
        high_fraction_limit: CARD_HIGH_FRACTION_LIMIT,
        high_diff_threshold: CARD_HIGH_DIFF,
        angles_ok,
        cells,
        cells_with_coverage,
        cells_ok,
        alpha_normal_agree,
        alpha_normal_bad_pixels: bad_pixels,
        alpha_normal_covered_pixels: covered_pixels,
        json_png_sizes_ok: export.json_png_sizes_ok,
        shaders_ok: export.shaders_ok,
        example_ok: export.example_ok,
        export,
        parallax_ok,
        parallax_limit: PARALLAX_MAX,
        parallax_raw_max,
        parallax_clamped_max,
        problems,
    })
}

/// Every covered pixel must hold a unit-length baked normal; transparent
/// pixels are not part of the card surface.
fn check_alpha_normal(card: &CardBake) -> (bool, usize, usize) {
    let mut covered = 0usize;
    let mut bad = 0usize;
    for (albedo, nd) in card
        .albedo
        .as_chunks::<4>()
        .0
        .iter()
        .zip(card.normal_depth.as_chunks::<4>().0.iter())
    {
        if albedo[3] == 0 {
            continue;
        }
        covered += 1;
        let n = Vec3::new(
            nd[0] as f32 / 255.0 * 2.0 - 1.0,
            nd[1] as f32 / 255.0 * 2.0 - 1.0,
            nd[2] as f32 / 255.0 * 2.0 - 1.0,
        );
        if (n.length() - 1.0).abs() > 0.12 || albedo[3] < 255 {
            bad += 1;
        }
    }
    (bad == 0 && covered > 0, bad, covered)
}

/// Sample the clamped parallax shift over the check directions and every cell
/// direction at several depths. The raw shift must reach the clamp (so the
/// test is real) and the clamped shift must stay inside it.
fn check_parallax(card: &CardBake, coverage: Coverage) -> (bool, f32, f32) {
    let inset = gutter_inset(card.cell);
    let mut raw_max = 0.0f32;
    let mut clamped_max = 0.0f32;
    let views_x = card.azimuth_views;
    let views_y = card.elevation_views;
    let full = coverage == Coverage::Full;
    for view in check_directions(coverage) {
        let (right, up) = card::card_basis(view);
        for column in 0..views_x {
            let azimuth = std::f32::consts::TAU * column as f32 / views_x as f32;
            for row in 0..views_y {
                let elevation = if full {
                    -std::f32::consts::FRAC_PI_2
                        + std::f32::consts::PI * (row as f32 + 0.5) / views_y as f32
                } else {
                    std::f32::consts::FRAC_PI_2 * (row as f32 + 0.5) / views_y as f32
                };
                let cell_dir = direction_from_angles(azimuth, elevation);
                // Depth values from the cell itself: sample covered pixels of
                // that cell across its centre column and rows.
                let mut depths = Vec::new();
                let origin_x = column * card.cell;
                let origin_y = row * card.cell;
                for step in 0..9 {
                    let px = (card.cell / 2 + step * (card.cell / 16)).min(card.cell - 1);
                    for py_step in [0usize, 2, 4, 6, 8] {
                        let py = (card.cell * py_step / 8).min(card.cell - 1);
                        let index = ((origin_y + py) * card.width + origin_x + px) * 4;
                        if card.albedo[index + 3] != 0 {
                            depths.push(card.normal_depth[index + 3] as f32 / 255.0);
                        }
                    }
                }
                if depths.is_empty() {
                    depths.push(0.25);
                    depths.push(0.0);
                    depths.push(0.5);
                }
                for depth in depths {
                    let raw = parallax_shift(cell_dir, view, right, up, depth, inset, f32::MAX);
                    let raw_len = (raw[0] * raw[0] + raw[1] * raw[1]).sqrt();
                    raw_max = raw_max.max(raw_len);
                    let shift =
                        parallax_shift(cell_dir, view, right, up, depth, inset, PARALLAX_MAX);
                    let len = (shift[0] * shift[0] + shift[1] * shift[1]).sqrt();
                    clamped_max = clamped_max.max(len);
                }
            }
        }
    }
    let ok = clamped_max <= PARALLAX_MAX + 1e-4 && raw_max > PARALLAX_MAX * 0.98;
    (ok, raw_max, clamped_max)
}

fn verify_export_in_temp(card: &CardBake, primary: &str) -> Result<CardExportCheck, String> {
    let count = TEMP_COUNT.fetch_add(1, Ordering::Relaxed);
    let mut dir: PathBuf = std::env::temp_dir();
    dir.push(format!("simp-card-check-{}-{count}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let result = (|| {
        card.write_dir_with_shader(&dir, primary)?;
        card::verify_export(&dir)
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use simp_core::card::Coverage;
    use simp_core::mesh::primitives;

    #[test]
    fn card_check_passes_a_cube_and_reports_the_gate() {
        let Ok((device, _queue)) = request_device() else {
            return;
        };
        drop(device);
        let mesh = primitives::cube(1.0);
        let hair = Hair::default();
        let settings = CardSettings {
            cell: simp_core::card::MIN_CELL,
            ..CardSettings::default()
        };
        let report = check_card(&mesh, &hair, settings, "bevy").expect("card check");
        assert!(report.ok, "card check problems: {:?}", report.problems);
        assert_eq!(report.angles.len(), CARD_ANGLE_COUNT);
        assert_eq!(report.cells, 32);
        assert_eq!(report.cells_with_coverage, 32);
        assert!(report.angles_ok);
        assert!(report.alpha_normal_agree);
        assert!(report.json_png_sizes_ok);
        assert!(report.shaders_ok);
        assert!(report.example_ok);
        assert!(report.parallax_ok);
        assert!(report.worst_mean < CARD_MEAN_LIMIT);
        assert!(report.worst_high_fraction < CARD_HIGH_FRACTION_LIMIT);
        assert_eq!(report.high_diff_threshold, 32);
        assert_eq!(report.render_size, CARD_CHECK_SIZE);
        let json = serde_json::to_value(&report).expect("json");
        assert_eq!(json["ok"], true);
        assert!(json["angles"].as_array().expect("angles").len() == 16);
    }

    #[test]
    fn card_check_passes_the_recipe_07_mushroom() {
        let Ok((device, _queue)) = request_device() else {
            return;
        };
        drop(device);
        let mesh = simp_core::mesh::generate::generate_with_poly(
            "mushroom",
            7,
            1.0,
            simp_core::mesh::generate::PolyCount::Low,
        )
        .expect("mushroom");
        let report = check_card(&mesh, &Hair::default(), CardSettings::default(), "bevy")
            .expect("mushroom card check");
        assert!(report.ok, "mushroom card problems: {:?}", report.problems);
        assert_eq!(report.angles.len(), CARD_ANGLE_COUNT);
        assert!(report.angles_ok);
        assert!(report.worst_mean < CARD_MEAN_LIMIT);
        assert!(report.worst_high_fraction < CARD_HIGH_FRACTION_LIMIT);
        let max_high = report
            .angles
            .iter()
            .map(|angle| angle.high_fraction)
            .fold(0.0f64, f64::max);
        assert!(
            (report.worst_high_fraction - max_high).abs() < 1.0e-12,
            "worst_high_fraction {} should match max angle {}",
            report.worst_high_fraction,
            max_high
        );
        for angle in &report.angles {
            assert!(
                angle.mean_diff < CARD_MEAN_LIMIT,
                "angle {}: mean {:.2}/255",
                angle.index,
                angle.mean_diff
            );
            assert!(
                angle.high_fraction < CARD_HIGH_FRACTION_LIMIT,
                "angle {}: {:.2}% high",
                angle.index,
                angle.high_fraction * 100.0
            );
            assert!(angle.card_pixels > 0 && angle.mesh_pixels > 0);
        }
    }

    #[test]
    fn card_check_covers_the_quick_card_and_full_sphere() {
        let Ok((device, _queue)) = request_device() else {
            return;
        };
        drop(device);
        let mesh = primitives::cube(1.0);
        let hair = Hair::default();
        let quick = check_card(
            &mesh,
            &hair,
            CardSettings {
                cell: simp_core::card::MIN_CELL,
                ..CardSettings::quick()
            },
            "wgsl",
        )
        .expect("quick");
        assert!(quick.ok, "quick problems: {:?}", quick.problems);
        assert_eq!(quick.preset, "quick");
        assert_eq!(quick.cells, 1);
        assert_eq!(quick.angles.len(), 1);
        assert_eq!(quick.shader, "wgsl");
        let full = check_card(
            &mesh,
            &hair,
            CardSettings {
                cell: simp_core::card::MIN_CELL,
                coverage: Coverage::Full,
                ..CardSettings::default()
            },
            "bevy",
        )
        .expect("full card");
        assert!(full.ok, "full problems: {:?}", full.problems);
        assert_eq!(full.coverage, "full");
        assert_eq!(full.angles.len(), 16);
    }

    #[test]
    fn empty_scene_and_unknown_shader_are_refused() {
        let error = check_card(
            &Mesh::default(),
            &Hair::default(),
            CardSettings::default(),
            "bevy",
        )
        .expect_err("empty scene");
        assert!(error.contains("empty"), "{error}");
        let error = check_card(
            &primitives::cube(1.0),
            &Hair::default(),
            CardSettings::default(),
            "glsl",
        )
        .expect_err("bad shader");
        assert!(error.contains("unknown card shader"), "{error}");
    }
}
