//! Shared PNG and JPEG decoding for reference sheets and picker thumbnails.

use std::io::{BufRead, Cursor, Seek};
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use image::ImageDecoder as _;

/// Decode an image reader with its EXIF orientation applied. `label` names the
/// image in error messages.
fn decode_reader<R: BufRead + Seek>(
    reader: image::ImageReader<R>,
    label: &str,
) -> Result<image::DynamicImage, String> {
    let reader = reader
        .with_guessed_format()
        .map_err(|error| format!("cannot read {label}: {error}"))?;
    let mut decoder = reader
        .into_decoder()
        .map_err(|error| format!("cannot decode {label}: {error}"))?;
    // Phone and scanner JPEGs often store their turn in EXIF.
    let orientation = decoder
        .orientation()
        .map_err(|error| format!("cannot decode {label}: {error}"))?;
    let mut decoded = image::DynamicImage::from_decoder(decoder)
        .map_err(|error| format!("cannot decode {label}: {error}"))?;
    decoded.apply_orientation(orientation);
    Ok(decoded)
}

/// Decode a PNG or JPEG file with its EXIF orientation applied.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn decode_image(path: &Path) -> Result<image::DynamicImage, String> {
    let label = path.display().to_string();
    let reader =
        image::ImageReader::open(path).map_err(|error| format!("cannot open {label}: {error}"))?;
    decode_reader(reader, &label)
}

/// Decode PNG or JPEG bytes with EXIF orientation applied. `name` names the
/// image in error messages.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn decode_image_bytes(bytes: &[u8], name: &str) -> Result<image::DynamicImage, String> {
    let reader = image::ImageReader::new(Cursor::new(bytes));
    decode_reader(reader, name)
}
