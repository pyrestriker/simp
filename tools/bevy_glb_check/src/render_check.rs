//! Offscreen render pixel checks for the painted cube fixture.

use std::path::Path;

pub const SHOT_W: u32 = 900;
pub const SHOT_H: u32 = 700;

pub fn check_render(path: &Path) -> Result<Vec<(bool, String)>, String> {
    let image = image::open(path)
        .map_err(|error| format!("cannot open {}: {error}", path.display()))?
        .to_rgb8();
    if image.width() != SHOT_W || image.height() != SHOT_H {
        return Err(format!(
            "render is {}x{}, expected {SHOT_W}x{SHOT_H}",
            image.width(),
            image.height()
        ));
    }
    let pixel = |x: u32, y: u32| -> [u8; 3] {
        let p = image.get_pixel(x, y);
        [p[0], p[1], p[2]]
    };
    let background = pixel(0, 0);
    let mut foreground = 0usize;
    for y in 0..SHOT_H {
        for x in 0..SHOT_W {
            let p = pixel(x, y);
            let diff = (p[0] as i32 - background[0] as i32).abs()
                + (p[1] as i32 - background[1] as i32).abs()
                + (p[2] as i32 - background[2] as i32).abs();
            if diff > 30 {
                foreground += 1;
            }
        }
    }
    let mut checks = Vec::new();
    checks.push((
        foreground > 50_000,
        format!("render has {foreground} foreground pixels"),
    ));

    let front = pixel(370, 390);
    checks.push((
        front[0] > 180 && front[1] < 120 && front[2] < 120,
        format!("front face is red: {front:?}"),
    ));
    let right = pixel(550, 380);
    checks.push((
        right[1] > 70 && right[0] < 80 && right[2] < 100,
        format!("right face is green: {right:?}"),
    ));
    let top = pixel(450, 235);
    checks.push((
        top[2] > 180 && top[0] < 120 && top[1] < 150,
        format!("top face is blue: {top:?}"),
    ));

    let mut brightest = [0u8; 3];
    for y in 300..420 {
        for x in 280..470 {
            let p = pixel(x, y);
            if p[0] as u32 + p[1] as u32 + p[2] as u32
                > brightest[0] as u32 + brightest[1] as u32 + brightest[2] as u32
            {
                brightest = p;
            }
        }
    }
    checks.push((
        brightest[0] > 240 && brightest[1] > 240 && brightest[2] > 240,
        format!("front bar has a sharp highlight: {brightest:?}"),
    ));

    let luma = |x: u32, y: u32| -> f32 {
        let p = pixel(x, y);
        0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32
    };
    let band = |x0: u32, y0: u32, x1: u32, y1: u32| -> (f32, f32) {
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for y in y0..y1 {
            for x in x0..x1 {
                let value = luma(x, y);
                min = min.min(value);
                max = max.max(value);
            }
        }
        (min, max)
    };

    // Key light is upper-left-front. A raised edge is bright on its upper or
    // left side and dark on its lower or right side; a sunken edge is the
    // opposite. These checks fail if the normal map or tangent handedness is
    // flipped.
    let (bar_lower_min, bar_lower_max) = band(350, 350, 385, 380);
    let (_, bar_upper_max) = band(350, 315, 385, 345);
    checks.push((
        bar_upper_max > bar_lower_max + 30.0 && bar_lower_min < 90.0,
        format!(
            "raised bar: upper edge bright (max {bar_upper_max:.0}), lower edge dark (min {bar_lower_min:.0})"
        ),
    ));

    let (groove_left_min, groove_left_max) = band(310, 420, 322, 450);
    let (_, groove_right_max) = band(338, 420, 348, 450);
    checks.push((
        groove_right_max > groove_left_max + 15.0 && groove_left_min < 80.0,
        format!(
            "sunken groove: left edge dark (min {groove_left_min:.0}), right edge bright (max {groove_right_max:.0})"
        ),
    ));

    let (dot_upper_left_min, dot_upper_left_max) = band(382, 440, 402, 462);
    let (dot_lower_right_min, dot_lower_right_max) = band(410, 468, 435, 490);
    checks.push((
        dot_upper_left_max > dot_lower_right_max + 3.0
            && dot_upper_left_min > dot_lower_right_min + 8.0,
        format!(
            "raised dot: upper-left edge bright (max {dot_upper_left_max:.0}), lower-right edge dark (min {dot_lower_right_min:.0})"
        ),
    ));
    Ok(checks)
}
