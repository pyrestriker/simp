//! Native animation writers for `simp shot --fps --duration`.
//!
//! Frames are streamed from the renderer one at a time. A folder output writes
//! `frame_000000.png` files, `.apng`/`.png` writes an animated PNG that plays
//! once, and `.avi` writes an MJPEG AVI with an index. No temporary `.simp`
//! files and no external encoder are used.

use std::fs::{self, File};
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

/// Height of an AVI `BITMAPINFOHEADER` structure.
const BITMAPINFOHEADER_SIZE: u32 = 40;
/// MJPEG quality passed to the built-in JPEG encoder.
const MJPEG_QUALITY: u8 = 90;

/// Output kind chosen from `--out`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputKind {
    Frames,
    Apng,
    Avi,
}

/// Pick the animation output kind for `out`. Existing folders and paths
/// without an extension are frame folders; `.apng` and `.png` are animated
/// PNG files; `.avi` is an MJPEG AVI file.
fn output_kind(out: &Path) -> Result<OutputKind, String> {
    if out.is_dir() {
        return Ok(OutputKind::Frames);
    }
    match out.extension() {
        None => Ok(OutputKind::Frames),
        Some(extension) => {
            let extension = extension.to_string_lossy().to_ascii_lowercase();
            match extension.as_str() {
                "apng" | "png" => Ok(OutputKind::Apng),
                "avi" => Ok(OutputKind::Avi),
                "gif" | "mp4" | "webm" | "mov" | "mkv" | "m4v" => Err(format!(
                    "cannot write {} natively: SIMP writes .apng, .avi or a PNG frame folder; use a folder for frames or .apng or .avi for a clip",
                    out.display()
                )),
                _ => Err(format!(
                    "unknown animation output {}: use a folder, .apng or .avi",
                    out.display()
                )),
            }
        }
    }
}

/// Export `frames` rendered frames to `out` at `fps`. `render` is called with
/// the frame index `0..frames` and must return RGBA8 pixels of
/// `width * height * 4` bytes. The chosen output is written to a temporary
/// file or folder first, then renamed into place; on failure nothing is left
/// at `out`.
pub fn export_animation<F>(
    out: &Path,
    width: u32,
    height: u32,
    fps: f32,
    frames: u32,
    render: F,
) -> Result<String, String>
where
    F: FnMut(u32) -> Result<Vec<u8>, String>,
{
    if width == 0 || height == 0 {
        return Err("shot width and height must be at least 1 pixel".into());
    }
    if frames == 0 {
        return Err("an animation needs at least one frame".into());
    }
    if !fps.is_finite() || fps <= 0.0 {
        return Err("animation fps must be a positive finite number".into());
    }
    let kind = output_kind(out)?;
    match kind {
        OutputKind::Frames => write_frames(out, width, height, fps, frames, render),
        OutputKind::Apng => write_apng(out, width, height, fps, frames, render),
        OutputKind::Avi => write_avi(out, width, height, fps, frames, render),
    }
}

fn expected_bytes(width: u32, height: u32) -> usize {
    width as usize * height as usize * 4
}

fn display_number(value: f32) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn success_message(
    out: &Path,
    label: &str,
    width: u32,
    height: u32,
    fps: f32,
    frames: u32,
) -> String {
    let seconds = frames as f64 / fps as f64;
    let frame_word = if frames == 1 { "frame" } else { "frames" };
    format!(
        "wrote {} ({frames} {label} {frame_word}, {width}x{height}, {} fps, {} s)",
        out.display(),
        display_number(fps),
        display_number(seconds as f32)
    )
}

fn checked_frame(index: u32, pixels: Vec<u8>, expected: usize) -> Result<Vec<u8>, String> {
    if pixels.len() != expected {
        return Err(format!(
            "frame {index} has {} bytes, expected {expected}",
            pixels.len()
        ));
    }
    Ok(pixels)
}

/// Write an output file through a sibling temporary file and rename it into
/// place only after `write` succeeds.
fn write_atomic_file(
    path: &Path,
    write: impl FnOnce(&mut File) -> Result<(), String>,
) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .ok_or_else(|| format!("cannot write {}: missing file name", path.display()))?;
    let tmp = parent.join(format!(
        ".{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id()
    ));
    let _ = fs::remove_file(&tmp);
    let result = (|| {
        let mut file = File::create(&tmp)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        write(&mut file)?;
        file.sync_all()
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(&tmp);
        return Err(error);
    }
    if let Err(error) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("cannot write {}: {error}", path.display()));
    }
    Ok(())
}

/// Write a PNG frame folder. The target folder must not exist or must be
/// empty. Frames are rendered into a sibling temporary folder first and
/// renamed into place when all frames succeed.
fn write_frames<F>(
    out: &Path,
    width: u32,
    height: u32,
    fps: f32,
    frames: u32,
    mut render: F,
) -> Result<String, String>
where
    F: FnMut(u32) -> Result<Vec<u8>, String>,
{
    match fs::symlink_metadata(out) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() {
                return Err(format!(
                    "--out {} must not be a symbolic link",
                    out.display()
                ));
            }
            if !metadata.is_dir() {
                return Err(format!(
                    "--out {} exists and is not a folder",
                    out.display()
                ));
            }
            let mut entries = fs::read_dir(out)
                .map_err(|error| format!("cannot write {}: {error}", out.display()))?;
            if entries.next().is_some() {
                return Err(format!(
                    "--out {} is not empty; choose a new or empty folder",
                    out.display()
                ));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("cannot write {}: {error}", out.display())),
    }
    let parent = out
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = out
        .file_name()
        .ok_or_else(|| format!("cannot write {}: missing folder name", out.display()))?;
    let tmp = parent.join(format!(
        ".{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&tmp);
    let result = (|| {
        fs::create_dir(&tmp).map_err(|error| format!("cannot write {}: {error}", out.display()))?;
        for index in 0..frames {
            let pixels = checked_frame(index, render(index)?, expected_bytes(width, height))?;
            let frame_path = tmp.join(format!("frame_{index:06}.png"));
            crate::write_png(&frame_path, width, height, &pixels)
                .map_err(|error| format!("cannot write {}: {error}", out.display()))?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&tmp);
        return Err(error);
    }
    if out.exists()
        && let Err(error) = fs::remove_dir(out)
    {
        let _ = fs::remove_dir_all(&tmp);
        return Err(format!("cannot write {}: {error}", out.display()));
    }
    if let Err(error) = fs::rename(&tmp, out) {
        let _ = fs::remove_dir_all(&tmp);
        return Err(format!("cannot write {}: {error}", out.display()));
    }
    Ok(success_message(out, "PNG", width, height, fps, frames))
}

/// Write an animated PNG using the built-in PNG crate's APNG chunks. Every
/// frame is full size, blended over the previous frame, and plays once.
fn write_apng<F>(
    out: &Path,
    width: u32,
    height: u32,
    fps: f32,
    frames: u32,
    mut render: F,
) -> Result<String, String>
where
    F: FnMut(u32) -> Result<Vec<u8>, String>,
{
    if width > u16::MAX as u32 || height > u16::MAX as u32 {
        return Err(format!(
            "APNG frames must fit in 65535x65535 pixels, got {width}x{height}"
        ));
    }
    let denominator = (fps * 100.0).round() as u32;
    if denominator == 0 || denominator > u16::MAX as u32 {
        return Err("fps is out of range for APNG frame delays".into());
    }
    let divisor = gcd(100, denominator);
    let delay_numerator = (100 / divisor) as u16;
    let delay_denominator = (denominator / divisor) as u16;
    write_atomic_file(out, |file| {
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .set_animated(frames, 1)
            .map_err(|error| format!("cannot write {}: {error}", out.display()))?;
        let mut writer = encoder
            .write_header()
            .map_err(|error| format!("cannot write {}: {error}", out.display()))?;
        writer
            .set_frame_delay(delay_numerator, delay_denominator)
            .map_err(|error| format!("cannot write {}: {error}", out.display()))?;
        for index in 0..frames {
            let pixels = checked_frame(index, render(index)?, expected_bytes(width, height))?;
            writer
                .write_image_data(&pixels)
                .map_err(|error| format!("cannot write {}: {error}", out.display()))?;
        }
        writer
            .finish()
            .map_err(|error| format!("cannot write {}: {error}", out.display()))?;
        Ok(())
    })?;
    Ok(success_message(out, "APNG", width, height, fps, frames))
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a.max(1)
}

/// Convert RGBA8 pixels to RGB8 and encode one baseline JPEG frame.
fn encode_mjpeg(rgba: &[u8], width: u32, height: u32, index: u32) -> Result<Vec<u8>, String> {
    let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
    for pixel in rgba.as_chunks::<4>().0 {
        rgb.extend_from_slice(&pixel[..3]);
    }
    let mut jpeg = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, MJPEG_QUALITY);
    encoder
        .encode(&rgb, width, height, image::ExtendedColorType::Rgb8)
        .map_err(|error| format!("cannot encode frame {index} as JPEG: {error}"))?;
    Ok(jpeg)
}

fn push_u16(buffer: &mut Vec<u8>, value: u16) {
    buffer.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(buffer: &mut Vec<u8>, value: u32) {
    buffer.extend_from_slice(&value.to_le_bytes());
}

fn push_i16(buffer: &mut Vec<u8>, value: i16) {
    buffer.extend_from_slice(&value.to_le_bytes());
}

fn write_io(file: &mut File, bytes: &[u8], out: &Path) -> Result<(), String> {
    file.write_all(bytes)
        .map_err(|error| format!("cannot write {}: {error}", out.display()))
}

fn seek_io(file: &mut File, position: u64, out: &Path) -> Result<(), String> {
    file.seek(SeekFrom::Start(position))
        .map(|_| ())
        .map_err(|error| format!("cannot write {}: {error}", out.display()))
}

/// Write a Motion JPEG AVI: RIFF `AVI ` container with one video stream
/// (`MJPG`), `00dc` frame chunks and an `idx1` keyframe index.
fn write_avi<F>(
    out: &Path,
    width: u32,
    height: u32,
    fps: f32,
    frames: u32,
    mut render: F,
) -> Result<String, String>
where
    F: FnMut(u32) -> Result<Vec<u8>, String>,
{
    if width > i32::MAX as u32 || height > i32::MAX as u32 {
        return Err(format!(
            "AVI frames must fit in 32-bit signed dimensions, got {width}x{height}"
        ));
    }
    let rate = (fps * 1000.0).round();
    if !rate.is_finite() || rate < 1.0 || rate > u32::MAX as f32 {
        return Err("fps is out of range for AVI timing".into());
    }
    let rate = rate as u32;
    let microsec_per_frame = (1_000_000.0 / fps).round().clamp(1.0, u32::MAX as f32) as u32;
    write_atomic_file(out, |file| {
        let mut header = Vec::with_capacity(212);
        header.extend_from_slice(b"RIFF");
        push_u32(&mut header, 0); // patched with the final file size
        header.extend_from_slice(b"AVI ");
        header.extend_from_slice(b"LIST");
        push_u32(&mut header, 192);
        header.extend_from_slice(b"hdrl");
        header.extend_from_slice(b"avih");
        push_u32(&mut header, 56);
        push_u32(&mut header, microsec_per_frame);
        push_u32(&mut header, 0); // maximum bytes per second (unknown while streaming)
        push_u32(&mut header, 0); // padding granularity
        push_u32(&mut header, 0x10); // AVIF_HASINDEX
        push_u32(&mut header, frames);
        push_u32(&mut header, 0); // initial frames
        push_u32(&mut header, 1); // streams
        push_u32(&mut header, 0); // suggested buffer size (patched after encoding)
        push_u32(&mut header, width);
        push_u32(&mut header, height);
        for _ in 0..4 {
            push_u32(&mut header, 0);
        }
        header.extend_from_slice(b"LIST");
        push_u32(&mut header, 116);
        header.extend_from_slice(b"strl");
        header.extend_from_slice(b"strh");
        push_u32(&mut header, 56);
        header.extend_from_slice(b"vids");
        header.extend_from_slice(b"MJPG");
        push_u32(&mut header, 0); // flags
        push_u16(&mut header, 0); // priority
        push_u16(&mut header, 0); // language
        push_u32(&mut header, 0); // initial frames
        push_u32(&mut header, 1000); // scale: rate / 1000 frames per second
        push_u32(&mut header, rate);
        push_u32(&mut header, 0); // start
        push_u32(&mut header, frames); // length
        push_u32(&mut header, 0); // suggested buffer size (patched after encoding)
        push_u32(&mut header, 0); // quality: use the encoder default
        push_u32(&mut header, 0); // sample size: variable
        push_i16(&mut header, 0);
        push_i16(&mut header, 0);
        push_i16(&mut header, width.min(i16::MAX as u32) as i16);
        push_i16(&mut header, height.min(i16::MAX as u32) as i16);
        header.extend_from_slice(b"strf");
        push_u32(&mut header, BITMAPINFOHEADER_SIZE);
        push_u32(&mut header, BITMAPINFOHEADER_SIZE);
        push_u32(&mut header, width);
        push_u32(&mut header, height);
        push_u16(&mut header, 1); // planes
        push_u16(&mut header, 24); // bits per pixel
        header.extend_from_slice(b"MJPG");
        push_u32(&mut header, width.saturating_mul(height).saturating_mul(3));
        for _ in 0..4 {
            push_u32(&mut header, 0);
        }
        debug_assert_eq!(header.len(), 212);

        let mut position = header.len() as u64;
        write_io(file, &header, out)?;
        write_io(file, b"LIST", out)?;
        let movi_size_offset = position + 4;
        write_io(file, &0u32.to_le_bytes(), out)?;
        write_io(file, b"movi", out)?;
        position += 12;
        let movi_fourcc_position = position - 4;

        let mut entries: Vec<(u32, u32)> = Vec::with_capacity(frames as usize);
        let mut largest_frame = 0u32;
        for index in 0..frames {
            let pixels = checked_frame(index, render(index)?, expected_bytes(width, height))?;
            let jpeg = encode_mjpeg(&pixels, width, height, index)?;
            let size = u32::try_from(jpeg.len())
                .map_err(|_| format!("frame {index} is too large for an AVI chunk"))?;
            if position > u32::MAX as u64 {
                return Err(format!(
                    "{} would exceed the 4 GB AVI limit; write a PNG frame folder instead",
                    out.display()
                ));
            }
            let offset = u32::try_from(position - movi_fourcc_position).map_err(|_| {
                format!(
                    "{} would exceed the 4 GB AVI limit; write a PNG frame folder instead",
                    out.display()
                )
            })?;
            write_io(file, b"00dc", out)?;
            write_io(file, &size.to_le_bytes(), out)?;
            write_io(file, &jpeg, out)?;
            position += 8 + size as u64;
            if size % 2 == 1 {
                write_io(file, &[0], out)?;
                position += 1;
            }
            entries.push((offset, size));
            largest_frame = largest_frame.max(size);
        }
        if position > u32::MAX as u64 + 8 {
            return Err(format!(
                "{} would exceed the 4 GB AVI limit; write a PNG frame folder instead",
                out.display()
            ));
        }
        let movi_size = u32::try_from(position - movi_fourcc_position).map_err(|_| {
            format!(
                "{} would exceed the 4 GB AVI limit; write a PNG frame folder instead",
                out.display()
            )
        })?;
        seek_io(file, movi_size_offset, out)?;
        write_io(file, &movi_size.to_le_bytes(), out)?;

        let mut index_chunk = Vec::with_capacity(8 + frames as usize * 16);
        index_chunk.extend_from_slice(b"idx1");
        push_u32(&mut index_chunk, frames * 16);
        for (offset, size) in &entries {
            index_chunk.extend_from_slice(b"00dc");
            push_u32(&mut index_chunk, 0x10); // AVIIF_KEYFRAME
            push_u32(&mut index_chunk, *offset);
            push_u32(&mut index_chunk, *size);
        }
        seek_io(file, position, out)?;
        write_io(file, &index_chunk, out)?;
        position += index_chunk.len() as u64;
        if position > u32::MAX as u64 + 8 {
            return Err(format!(
                "{} would exceed the 4 GB AVI limit; write a PNG frame folder instead",
                out.display()
            ));
        }

        let riff_size = (position - 8) as u32;
        seek_io(file, 4, out)?;
        write_io(file, &riff_size.to_le_bytes(), out)?;
        seek_io(file, 60, out)?;
        write_io(file, &largest_frame.to_le_bytes(), out)?;
        seek_io(file, 144, out)?;
        write_io(file, &largest_frame.to_le_bytes(), out)?;
        Ok(())
    })?;
    Ok(success_message(
        out,
        "MJPEG AVI",
        width,
        height,
        fps,
        frames,
    ))
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    fn test_dir(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("simp-anim-export-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Two solid-color frames of a tiny asymmetric image.
    fn solid_frame(index: u32) -> Vec<u8> {
        let width = 8u32;
        let height = 6u32;
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for _x in 0..width {
                let (r, g, b) = if index == 0 {
                    (220, 20, 20)
                } else {
                    (20, 30, 220)
                };
                let shade = if y == 0 { 255 } else { 0 };
                pixels.extend_from_slice(&[r, g, b.max(shade), 255]);
            }
        }
        pixels
    }

    #[test]
    fn output_kind_picks_frames_apng_and_avi() {
        let dir = test_dir("kinds");
        assert_eq!(output_kind(&dir).unwrap(), OutputKind::Frames);
        assert_eq!(
            output_kind(&dir.join("frames")).unwrap(),
            OutputKind::Frames
        );
        assert_eq!(
            output_kind(&dir.join("clip.apng")).unwrap(),
            OutputKind::Apng
        );
        assert_eq!(
            output_kind(&dir.join("clip.PNG")).unwrap(),
            OutputKind::Apng
        );
        assert_eq!(output_kind(&dir.join("clip.avi")).unwrap(), OutputKind::Avi);
        let error = output_kind(&dir.join("clip.mp4")).unwrap_err();
        assert!(
            error.contains(".apng") && error.contains(".avi") && error.contains("folder"),
            "{error}"
        );
        let error = output_kind(&dir.join("clip.gif")).unwrap_err();
        assert!(error.contains(".apng"), "{error}");
        let error = output_kind(&dir.join("clip.xyz")).unwrap_err();
        assert!(error.contains("unknown animation output"), "{error}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn frame_folder_writes_pngs_and_refuses_bad_targets_and_cleans_up() {
        let dir = test_dir("frames");
        let out = dir.join("frames");
        let mut calls = 0;
        let message = export_animation(&out, 8, 6, 2.0, 3, |index| {
            calls += 1;
            Ok(solid_frame(index % 2))
        })
        .expect("frame folder");
        assert_eq!(calls, 3);
        assert!(message.contains("wrote"), "{message}");
        assert!(message.contains("3 PNG frames"), "{message}");
        assert!(message.contains("8x6"), "{message}");
        assert!(message.contains("2 fps"), "{message}");
        assert!(message.contains("1.5 s"), "{message}");
        for index in 0..3 {
            let path = out.join(format!("frame_{index:06}.png"));
            let image = image::open(&path)
                .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
                .to_rgba8();
            assert_eq!(image.dimensions(), (8, 6));
            let expected = solid_frame(index % 2);
            assert_eq!(image.as_raw(), &expected);
        }

        // An existing empty folder is allowed.
        let empty = dir.join("empty");
        fs::create_dir(&empty).unwrap();
        export_animation(&empty, 8, 6, 2.0, 1, |_| Ok(solid_frame(0))).expect("empty folder");
        assert!(empty.join("frame_000000.png").exists());

        // A non-empty folder is refused before any frame is rendered.
        let used = dir.join("used");
        fs::create_dir(&used).unwrap();
        fs::write(used.join("keep.txt"), b"keep").unwrap();
        let mut calls = 0;
        let error = export_animation(&used, 8, 6, 2.0, 1, |_| {
            calls += 1;
            Ok(solid_frame(0))
        })
        .unwrap_err();
        assert!(error.contains("is not empty"), "{error}");
        assert_eq!(calls, 0, "a bad target must fail before rendering");
        assert_eq!(fs::read(used.join("keep.txt")).unwrap(), b"keep");

        // A symlinked folder is refused up front and its target stays empty.
        #[cfg(unix)]
        {
            let real_empty = dir.join("real_empty");
            fs::create_dir(&real_empty).unwrap();
            let link = dir.join("link_frames");
            std::os::unix::fs::symlink(&real_empty, &link).unwrap();
            let mut calls = 0;
            let error = export_animation(&link, 8, 6, 2.0, 1, |_| {
                calls += 1;
                Ok(solid_frame(0))
            })
            .unwrap_err();
            assert!(error.contains("symbolic link"), "{error}");
            assert_eq!(calls, 0, "a symlink target must fail before rendering");
            assert_eq!(fs::read_dir(&real_empty).unwrap().count(), 0);
        }

        // A failed render leaves no output folder and no temp folder.
        let failed = dir.join("failed");
        let error = export_animation(&failed, 8, 6, 2.0, 2, |index| {
            if index == 1 {
                Err("stop at second frame".into())
            } else {
                Ok(solid_frame(index))
            }
        })
        .unwrap_err();
        assert_eq!(error, "stop at second frame");
        assert!(!failed.exists(), "failed output must not exist");
        let leftovers = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp"))
            .count();
        assert_eq!(leftovers, 0, "temporary folders must be removed");
        let _ = fs::remove_dir_all(&dir);
    }

    fn read_bytes(path: &Path) -> Vec<u8> {
        let mut bytes = Vec::new();
        File::open(path).unwrap().read_to_end(&mut bytes).unwrap();
        bytes
    }

    #[test]
    fn apng_has_animation_chunks_two_frames_and_expected_delays() {
        let dir = test_dir("apng");
        let out = dir.join("clip.apng");
        let message =
            export_animation(&out, 8, 6, 2.0, 2, |index| Ok(solid_frame(index))).expect("apng");
        assert!(message.contains("2 APNG frames"), "{message}");
        assert!(message.contains("8x6"), "{message}");
        assert!(message.contains("2 fps"), "{message}");
        drop(message);

        let decoder = png::Decoder::new(std::io::BufReader::new(File::open(&out).unwrap()));
        let mut reader = decoder.read_info().expect("read APNG info");
        let animation = reader
            .info()
            .animation_control
            .as_ref()
            .expect("acTL chunk");
        assert_eq!(animation.num_frames, 2);
        assert_eq!(animation.num_plays, 1);
        let mut frames = Vec::new();
        let mut delays = Vec::new();
        for index in 0..2 {
            let mut buffer = vec![0u8; reader.output_buffer_size().unwrap()];
            let info = reader.next_frame(&mut buffer).expect("decode APNG frame");
            assert_eq!((info.width, info.height), (8, 6));
            assert_eq!(info.color_type, png::ColorType::Rgba);
            let delay = reader.info().frame_control.as_ref().expect("fcTL");
            delays.push((delay.delay_num, delay.delay_den));
            frames.push(buffer[..info.buffer_size()].to_vec());
            assert_eq!(frames[index as usize], solid_frame(index));
        }
        assert_eq!(delays, vec![(1, 2), (1, 2)]);

        // `.png` is accepted as an animated PNG alias too.
        let alias = dir.join("alias.png");
        let message =
            export_animation(&alias, 8, 6, 2.0, 1, |_| Ok(solid_frame(0))).expect("animated .png");
        assert!(message.contains("1 APNG frame,"), "{message}");
        let alias_decoder = png::Decoder::new(std::io::BufReader::new(File::open(&alias).unwrap()));
        let alias_reader = alias_decoder.read_info().expect("read animated .png info");
        assert_eq!(
            alias_reader
                .info()
                .animation_control
                .as_ref()
                .unwrap()
                .num_frames,
            1
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// Read little-endian u32 from `bytes` at `offset`.
    fn le_u32(bytes: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
    }

    struct ParsedAvi {
        width: u32,
        height: u32,
        rate: u32,
        scale: u32,
        frames: u32,
        chunks: Vec<Vec<u8>>,
        entries: Vec<(u32, u32)>,
    }

    /// Parse the RIFF/AVI header, frame chunks and index.
    fn parse_avi(bytes: &[u8]) -> ParsedAvi {
        assert_eq!(bytes.len(), le_u32(bytes, 4) as usize + 8);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"AVI ");
        assert_eq!(&bytes[12..16], b"LIST");
        assert_eq!(le_u32(bytes, 16), 192);
        assert_eq!(&bytes[20..24], b"hdrl");
        assert_eq!(&bytes[24..28], b"avih");
        assert_eq!(le_u32(bytes, 28), 56);
        let microsec = le_u32(bytes, 32);
        let total_frames = le_u32(bytes, 48);
        let width = le_u32(bytes, 64);
        let height = le_u32(bytes, 68);
        assert_eq!(total_frames, 2);
        assert_eq!(microsec, 500_000);
        assert_eq!(&bytes[100..104], b"strh");
        assert_eq!(le_u32(bytes, 104), 56);
        assert_eq!(&bytes[108..116], b"vidsMJPG");
        let scale = le_u32(bytes, 128);
        let rate = le_u32(bytes, 132);
        let length = le_u32(bytes, 140);
        assert_eq!((scale, rate, length), (1000, 2000, 2));
        assert_eq!(&bytes[164..168], b"strf");
        assert_eq!(le_u32(bytes, 168), 40);
        assert_eq!(le_u32(bytes, 172), 40);
        assert_eq!(&bytes[188..192], b"MJPG");
        assert_eq!(&bytes[212..216], b"LIST");
        let movi_size = le_u32(bytes, 216) as usize;
        assert_eq!(&bytes[220..224], b"movi");
        assert_eq!(movi_size, bytes.len() - 220 - 8 - 2 * 16);

        let mut chunks = Vec::new();
        let mut offset = 224;
        let movi_end = 220 + movi_size;
        while offset < movi_end {
            assert_eq!(&bytes[offset..offset + 4], b"00dc");
            let size = le_u32(bytes, offset + 4) as usize;
            let data_start = offset + 8;
            chunks.push(bytes[data_start..data_start + size].to_vec());
            assert_eq!(&chunks.last().unwrap()[..2], &[0xff, 0xd8]);
            assert_eq!(&chunks.last().unwrap()[size - 2..], &[0xff, 0xd9]);
            offset = data_start + size + (size % 2);
        }
        assert_eq!(offset, movi_end);
        assert_eq!(chunks.len(), 2);

        assert_eq!(&bytes[movi_end..movi_end + 4], b"idx1");
        let index_size = le_u32(bytes, movi_end + 4) as usize;
        assert_eq!(index_size, 2 * 16);
        let mut entries = Vec::new();
        for index in 0..2 {
            let entry = movi_end + 8 + index * 16;
            assert_eq!(&bytes[entry..entry + 4], b"00dc");
            assert_eq!(le_u32(bytes, entry + 4), 0x10);
            entries.push((le_u32(bytes, entry + 8), le_u32(bytes, entry + 12)));
        }
        // The first chunk starts four bytes after the `movi` FourCC.
        assert_eq!(entries[0].0, 4);
        assert_eq!(entries[0].1 as usize, chunks[0].len());
        assert_eq!(
            entries[1].0 as usize,
            chunks[0].len() + 8 + (chunks[0].len() % 2) + 4
        );
        assert_eq!(entries[1].1 as usize, chunks[1].len());
        ParsedAvi {
            width,
            height,
            rate,
            scale,
            frames: length,
            chunks,
            entries,
        }
    }

    #[test]
    fn avi_writes_two_playable_mjpeg_frames_and_an_index() {
        let dir = test_dir("avi");
        let out = dir.join("clip.avi");
        let message =
            export_animation(&out, 8, 6, 2.0, 2, |index| Ok(solid_frame(index))).expect("avi");
        assert!(message.contains("2 MJPEG AVI frames"), "{message}");
        assert!(message.contains("8x6"), "{message}");
        assert!(message.contains("2 fps"), "{message}");
        drop(message);
        let bytes = read_bytes(&out);
        let parsed = parse_avi(&bytes);
        assert_eq!(
            (
                parsed.width,
                parsed.height,
                parsed.rate,
                parsed.scale,
                parsed.frames
            ),
            (8, 6, 2000, 1000, 2)
        );
        assert_eq!(parsed.frames, parsed.chunks.len() as u32);
        assert_eq!(parsed.entries.len(), parsed.chunks.len());
        for (index, chunk) in parsed.chunks.iter().enumerate() {
            let decoded = image::load_from_memory(chunk)
                .expect("decode MJPEG frame")
                .to_rgb8();
            assert_eq!(decoded.dimensions(), (8, 6));
            // JPEG is lossy: check the frame colour instead of exact pixels.
            let center = decoded.get_pixel(4, 3);
            if index == 0 {
                assert!(center[0] > 170 && center[2] < 70, "{center:?}");
            } else {
                assert!(center[2] > 170 && center[0] < 70, "{center:?}");
            }
        }
        assert_ne!(parsed.chunks[0], parsed.chunks[1]);

        // A failed frame removes the temporary file and leaves no AVI.
        let failed = dir.join("failed.avi");
        let error = export_animation(&failed, 8, 6, 2.0, 2, |index| {
            if index == 1 {
                Err("render failed".into())
            } else {
                Ok(solid_frame(index))
            }
        })
        .unwrap_err();
        assert_eq!(error, "render failed");
        assert!(!failed.exists(), "failed AVI must not exist");
        let leftovers = fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp"))
            .count();
        assert_eq!(leftovers, 0, "temporary files must be removed");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bad_frame_size_is_refused_and_cleans_up() {
        let dir = test_dir("size");
        for name in ["bad.apng", "bad.avi", "bad_frames"] {
            let out = dir.join(name);
            let error = export_animation(&out, 8, 6, 2.0, 1, |_| Ok(vec![0; 4])).unwrap_err();
            assert!(error.contains("expected"), "{error}");
            assert!(!out.exists(), "{name} must not exist after a bad frame");
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
