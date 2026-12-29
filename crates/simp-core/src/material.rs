//! Shared material defaults and colour-space helpers.

/// Default mesh base colour, linear RGB, used by the viewport and exports.
pub const MESH_BASE_COLOR: [f32; 3] = [0.62, 0.68, 0.78];
/// Default mesh roughness, used by the viewport and exports.
pub const MESH_ROUGHNESS: f32 = 0.65;

/// Convert one linear colour channel to sRGB, clamped to 0..=1.
pub fn linear_to_srgb(channel: f32) -> f32 {
    let channel = channel.clamp(0.0, 1.0);
    if channel <= 0.003_130_8 {
        channel * 12.92
    } else {
        1.055 * channel.powf(1.0 / 2.4) - 0.055
    }
}

/// Convert one sRGB colour channel (0..=1) to linear RGB.
pub fn srgb_to_linear(channel: f32) -> f32 {
    let channel = channel.clamp(0.0, 1.0);
    if channel <= 0.040_45 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_and_linear_round_trip() {
        for channel in [0.0f32, 0.05, 0.2, 0.5, 0.8, 1.0] {
            let round_trip = linear_to_srgb(srgb_to_linear(channel));
            assert!(
                (round_trip - channel).abs() < 1e-5,
                "{channel} became {round_trip}"
            );
        }
    }
}
