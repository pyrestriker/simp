//! Turnaround reference sheets: front, side and back images drawn as
//! see-through sheets that stand on the floor (y = 0).
//!
//! The front sheet faces +Z (the modeling front), the side sheet faces +X and
//! the back sheet faces -Z. A sheet is drawn only when the camera is on its
//! facing side, so its image is never mirrored.

#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

use eframe::egui::{
    self, Color32, ColorImage, Context, Painter, Pos2, Rect, TextureHandle, TextureId,
    TextureOptions,
};
use glam::Vec3;
use simp_render::OrbitCamera;

use crate::gizmo::screen_of;

/// Which turnaround view a reference image shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetSlot {
    Front,
    Side,
    Back,
}

impl SheetSlot {
    /// All slots in dialog order.
    pub const ALL: [Self; 3] = [Self::Front, Self::Side, Self::Back];

    pub fn label(self) -> &'static str {
        match self {
            Self::Front => "Front",
            Self::Side => "Side",
            Self::Back => "Back",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Front => 0,
            Self::Side => 1,
            Self::Back => 2,
        }
    }

    /// Hit label of the slot's Choose button.
    pub fn choose_hit(self) -> &'static str {
        match self {
            Self::Front => "Reference Front",
            Self::Side => "Reference Side",
            Self::Back => "Reference Back",
        }
    }

    /// Hit label of the slot's Clear button.
    pub fn clear_hit(self) -> &'static str {
        match self {
            Self::Front => "Reference Front clear",
            Self::Side => "Reference Side clear",
            Self::Back => "Reference Back clear",
        }
    }
}

/// A normalized crop rectangle inside a source image. Values are fractions
/// from 0 to 1, with `left < right` and `top < bottom`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CropRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Default for CropRect {
    fn default() -> Self {
        Self::FULL
    }
}

impl CropRect {
    pub const FULL: Self = Self {
        left: 0.0,
        top: 0.0,
        right: 1.0,
        bottom: 1.0,
    };

    /// Build a crop rectangle, or `None` when a value is not finite, outside
    /// 0..=1, or leaves no width or height.
    pub fn new(left: f32, top: f32, right: f32, bottom: f32) -> Option<Self> {
        let finite = [left, top, right, bottom]
            .iter()
            .all(|value| value.is_finite());
        if !finite
            || left < 0.0
            || top < 0.0
            || right > 1.0
            || bottom > 1.0
            || left >= right
            || top >= bottom
        {
            return None;
        }
        Some(Self {
            left,
            top,
            right,
            bottom,
        })
    }

    /// Pixel bounds `(x, y, width, height)` of this crop in an image. Returns
    /// `None` when the rectangle is invalid or no pixels remain.
    pub fn pixel_bounds(self, width: u32, height: u32) -> Option<(u32, u32, u32, u32)> {
        if width == 0 || height == 0 {
            return None;
        }
        self.checked()?;
        let edge = |fraction: f32, length: u32| -> u32 {
            ((fraction * length as f32).round() as u32).min(length)
        };
        let x0 = edge(self.left, width);
        let x1 = edge(self.right, width);
        let y0 = edge(self.top, height);
        let y1 = edge(self.bottom, height);
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        Some((x0, y0, x1 - x0, y1 - y0))
    }

    fn checked(self) -> Option<Self> {
        Self::new(self.left, self.top, self.right, self.bottom)
    }
}

/// A decoded source image that can be cropped and loaded into one or more
/// reference views. Each view gets its own cropped texture, so the same file
/// can fill several views with different crops at the same time.
pub struct SheetSource {
    name: String,
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl SheetSource {
    /// Decode a PNG or JPEG image (with EXIF orientation) for the crop step.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn decode(path: &Path) -> Result<Self, String> {
        let decoded = crate::image_file::decode_image(path)?;
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| path.display().to_string());
        Self::from_decoded(&name, &path.display().to_string(), decoded)
    }

    /// Decode PNG or JPEG bytes (with EXIF orientation) for the crop step.
    /// `name` is shown in the dialog and used in error messages.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn decode_bytes(name: &str, bytes: &[u8]) -> Result<Self, String> {
        let decoded = crate::image_file::decode_image_bytes(bytes, name)?;
        Self::from_decoded(name, name, decoded)
    }

    fn from_decoded(name: &str, label: &str, decoded: image::DynamicImage) -> Result<Self, String> {
        let width = decoded.width();
        let height = decoded.height();
        if width == 0 || height == 0 {
            return Err(format!("{label} has no pixels"));
        }
        Ok(Self {
            name: name.to_string(),
            width,
            height,
            rgba: decoded.to_rgba8().into_raw(),
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Texture of the whole source image for the crop dialog preview.
    pub fn preview_texture(&self, ctx: &Context) -> TextureHandle {
        let image = ColorImage::from_rgba_unmultiplied(
            [self.width as usize, self.height as usize],
            &self.rgba,
        );
        ctx.load_texture("reference crop preview", image, TextureOptions::LINEAR)
    }

    /// Crop the decoded pixels to `crop`, returning the size and RGBA bytes.
    fn cropped_pixels(&self, crop: CropRect) -> Result<(u32, u32, Vec<u8>), String> {
        let Some((x, y, width, height)) = crop.pixel_bounds(self.width, self.height) else {
            return Err(format!(
                "the crop for {} must leave at least one pixel",
                self.name
            ));
        };
        let crop_width = width as usize;
        let crop_height = height as usize;
        let source_width = self.width as usize;
        let x = x as usize;
        let y = y as usize;
        let row_bytes = crop_width * 4;
        let mut rgba = Vec::with_capacity(row_bytes * crop_height);
        for row in y..y + crop_height {
            let start = (row * source_width + x) * 4;
            rgba.extend_from_slice(&self.rgba[start..start + row_bytes]);
        }
        Ok((width, height, rgba))
    }
}

struct SheetImage {
    name: String,
    texture: TextureHandle,
    width: u32,
    height: u32,
}

/// One sheet facing the camera: its texture and four projected corners as
/// `(screen position, image UV)` in top-left, top-right, bottom-right,
/// bottom-left order.
struct ReferenceQuad {
    texture: TextureId,
    corners: [(Pos2, Pos2); 4],
}

/// The loaded reference sheets and their shared world height.
pub struct ReferenceSheets {
    sheets: [Option<SheetImage>; 3],
    /// Height of every sheet in metres; the bottom sits on the floor (y = 0).
    pub height: f32,
}

impl Default for ReferenceSheets {
    fn default() -> Self {
        Self {
            sheets: [None, None, None],
            height: 1.0,
        }
    }
}

impl ReferenceSheets {
    pub fn name(&self, slot: SheetSlot) -> Option<&str> {
        self.sheets[slot.index()]
            .as_ref()
            .map(|sheet| sheet.name.as_str())
    }

    pub fn is_empty(&self) -> bool {
        self.sheets.iter().all(Option::is_none)
    }

    #[cfg(test)]
    pub fn texture_id(&self, slot: SheetSlot) -> Option<TextureId> {
        self.sheets[slot.index()]
            .as_ref()
            .map(|sheet| sheet.texture.id())
    }

    #[cfg(test)]
    pub fn pixel_size(&self, slot: SheetSlot) -> Option<(u32, u32)> {
        self.sheets[slot.index()]
            .as_ref()
            .map(|sheet| (sheet.width, sheet.height))
    }

    /// Decode an image (PNG or JPEG) and use the whole image for `slot`.
    #[cfg(test)]
    pub fn load(&mut self, ctx: &Context, slot: SheetSlot, path: &Path) -> Result<(), String> {
        let source = SheetSource::decode(path)?;
        self.load_source(ctx, slot, &source, CropRect::FULL)
    }

    /// Crop a decoded source image to `crop` and use it for `slot`. Each slot
    /// keeps its own cropped texture and size, so the same source can fill
    /// different views with different crops at the same time.
    pub fn load_source(
        &mut self,
        ctx: &Context,
        slot: SheetSlot,
        source: &SheetSource,
        crop: CropRect,
    ) -> Result<(), String> {
        let (width, height, rgba) = source.cropped_pixels(crop)?;
        let color = ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &rgba);
        let texture = ctx.load_texture(
            format!("reference {} {}", slot.label().to_lowercase(), source.name),
            color,
            TextureOptions::LINEAR,
        );
        self.sheets[slot.index()] = Some(SheetImage {
            name: source.name.clone(),
            texture,
            width,
            height,
        });
        Ok(())
    }

    pub fn clear(&mut self, slot: SheetSlot) {
        self.sheets[slot.index()] = None;
    }

    pub fn clear_all(&mut self) {
        self.sheets = [None, None, None];
    }

    /// The world corners of a sheet as top-left, top-right, bottom-right and
    /// bottom-left, with its facing normal and centre.
    fn world_corners(&self, slot: SheetSlot) -> Option<(Vec3, Vec3, [Vec3; 4])> {
        let sheet = self.sheets[slot.index()].as_ref()?;
        let height = self.height;
        let half_width = height * sheet.width as f32 / sheet.height as f32 * 0.5;
        let centre = Vec3::new(0.0, height * 0.5, 0.0);
        let (normal, corners) = match slot {
            SheetSlot::Front => (
                Vec3::Z,
                [
                    Vec3::new(-half_width, height, 0.0),
                    Vec3::new(half_width, height, 0.0),
                    Vec3::new(half_width, 0.0, 0.0),
                    Vec3::new(-half_width, 0.0, 0.0),
                ],
            ),
            SheetSlot::Side => (
                Vec3::X,
                [
                    Vec3::new(0.0, height, half_width),
                    Vec3::new(0.0, height, -half_width),
                    Vec3::new(0.0, 0.0, -half_width),
                    Vec3::new(0.0, 0.0, half_width),
                ],
            ),
            SheetSlot::Back => (
                Vec3::NEG_Z,
                [
                    Vec3::new(half_width, height, 0.0),
                    Vec3::new(-half_width, height, 0.0),
                    Vec3::new(-half_width, 0.0, 0.0),
                    Vec3::new(half_width, 0.0, 0.0),
                ],
            ),
        };
        Some((normal, centre, corners))
    }

    /// The sheets that face the camera, with their projected corners.
    fn quads(&self, camera: &OrbitCamera, rect: Rect) -> Vec<ReferenceQuad> {
        let eye = camera.eye();
        let uvs = [
            Pos2::new(0.0, 0.0),
            Pos2::new(1.0, 0.0),
            Pos2::new(1.0, 1.0),
            Pos2::new(0.0, 1.0),
        ];
        let mut quads = Vec::new();
        for slot in SheetSlot::ALL {
            let Some((normal, centre, world)) = self.world_corners(slot) else {
                continue;
            };
            // Hide sheets on the far side and nearly edge-on sheets, so a
            // side view does not flash the front or back sheet as a thin line.
            let to_eye = eye - centre;
            if normal.dot(to_eye) <= to_eye.length() * 0.05 {
                continue;
            }
            let Some(sheet) = self.sheets[slot.index()].as_ref() else {
                continue;
            };
            let mut projected = [Pos2::ZERO; 4];
            let mut in_front = true;
            for (index, corner) in world.iter().enumerate() {
                match screen_of(camera, rect, *corner) {
                    Some(at) => projected[index] = at,
                    None => {
                        in_front = false;
                        break;
                    }
                }
            }
            if !in_front {
                continue;
            }
            quads.push(ReferenceQuad {
                texture: sheet.texture.id(),
                corners: std::array::from_fn(|index| (projected[index], uvs[index])),
            });
        }
        quads
    }

    /// Draw the reference sheets over the viewport at `transparency` percent
    /// (0 is solid and 100 is invisible).
    pub fn draw(&self, painter: &Painter, camera: &OrbitCamera, rect: Rect, transparency: u8) {
        let alpha = reference_alpha(transparency);
        if alpha == 0 || self.is_empty() {
            return;
        }
        let color = Color32::from_white_alpha(alpha);
        for quad in self.quads(camera, rect) {
            let mut mesh = egui::Mesh::with_texture(quad.texture);
            for (pos, uv) in quad.corners {
                mesh.vertices.push(egui::epaint::Vertex { pos, uv, color });
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            painter.add(egui::Shape::mesh(mesh));
        }
    }
}

/// The alpha byte for a transparency percentage.
pub fn reference_alpha(transparency: u8) -> u8 {
    let clear = transparency.min(100) as f32 / 100.0;
    ((1.0 - clear) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("simp-reference-{}-{name}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    fn write_png(path: &Path, width: u32, height: u32) {
        let file = std::fs::File::create(path).expect("png file");
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let pixels = vec![200u8; (width * height * 4) as usize];
        encoder
            .write_header()
            .expect("header")
            .write_image_data(&pixels)
            .expect("pixels");
    }

    fn write_jpeg(path: &Path, orientation: Option<u16>) {
        use image::{ImageEncoder as _, Rgb, RgbImage};
        let mut bytes = Vec::new();
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 90);
        if let Some(value) = orientation {
            let mut exif = Vec::new();
            exif.extend_from_slice(b"II\x2a\x00\x08\x00\x00\x00");
            exif.extend_from_slice(&1u16.to_le_bytes());
            exif.extend_from_slice(&0x0112u16.to_le_bytes());
            exif.extend_from_slice(&3u16.to_le_bytes());
            exif.extend_from_slice(&1u32.to_le_bytes());
            exif.extend_from_slice(&value.to_le_bytes());
            exif.extend_from_slice(&[0, 0]);
            exif.extend_from_slice(&0u32.to_le_bytes());
            encoder.set_exif_metadata(exif).expect("exif");
        }
        let pixels = RgbImage::from_pixel(20, 10, Rgb([200, 120, 60]));
        encoder.encode_image(&pixels).expect("jpeg");
        std::fs::write(path, bytes).expect("write jpeg");
    }

    fn camera(yaw: f32, pitch: f32) -> OrbitCamera {
        OrbitCamera {
            target: Vec3::ZERO,
            distance: 4.0,
            yaw,
            pitch,
            ..OrbitCamera::default()
        }
    }

    #[test]
    fn sheets_load_names_and_bad_files_report_errors() {
        let dir = temp_dir("load");
        let png = dir.join("front.png");
        write_png(&png, 20, 10);
        let bad = dir.join("bad.png");
        std::fs::write(&bad, "not an image").expect("bad file");
        let ctx = Context::default();
        let mut sheets = ReferenceSheets::default();
        assert!(sheets.is_empty());
        assert_eq!(sheets.height, 1.0);
        sheets
            .load(&ctx, SheetSlot::Front, &png)
            .expect("load front");
        assert!(!sheets.is_empty());
        assert_eq!(sheets.name(SheetSlot::Front), Some("front.png"));
        assert_eq!(sheets.name(SheetSlot::Side), None);
        let error = sheets
            .load(&ctx, SheetSlot::Side, &bad)
            .expect_err("bad image");
        assert!(error.contains("cannot decode"), "{error}");
        assert!(!sheets.is_empty(), "the front sheet stays");
        assert_eq!(sheets.name(SheetSlot::Side), None);
        let error = sheets
            .load(&ctx, SheetSlot::Back, &dir.join("missing.png"))
            .expect_err("missing image");
        assert!(error.contains("cannot open"), "{error}");
        sheets.clear(SheetSlot::Front);
        assert!(sheets.is_empty());
        sheets.load(&ctx, SheetSlot::Side, &png).expect("load side");
        sheets.clear_all();
        assert!(sheets.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sheet_source_decodes_png_and_jpeg_bytes() {
        let dir = temp_dir("bytes");
        let png = dir.join("bytes.png");
        write_png(&png, 20, 10);
        let bytes = std::fs::read(&png).expect("read png");
        let source = SheetSource::decode_bytes("bytes.png", &bytes).expect("png bytes");
        assert_eq!(source.name(), "bytes.png");
        assert_eq!((source.width(), source.height()), (20, 10));

        let rotated = dir.join("rotated.jpg");
        write_jpeg(&rotated, Some(6));
        let bytes = std::fs::read(&rotated).expect("read jpeg");
        let source = SheetSource::decode_bytes("rotated.jpg", &bytes).expect("jpeg bytes");
        assert_eq!((source.width(), source.height()), (10, 20));

        let Err(error) = SheetSource::decode_bytes("bad.png", b"not an image") else {
            panic!("bad bytes must fail");
        };
        assert!(error.contains("bad.png"), "{error}");
        assert!(error.contains("cannot decode"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn crop_rect_validates_and_maps_to_pixels() {
        assert_eq!(CropRect::FULL.pixel_bounds(20, 10), Some((0, 0, 20, 10)));
        let left = CropRect::new(0.0, 0.0, 0.5, 1.0).expect("left half");
        assert_eq!(left.pixel_bounds(20, 10), Some((0, 0, 10, 10)));
        let band = CropRect::new(0.25, 0.2, 0.75, 0.8).expect("middle band");
        assert_eq!(band.pixel_bounds(20, 10), Some((5, 2, 10, 6)));
        assert_eq!(CropRect::new(0.5, 0.0, 0.5, 1.0), None);
        assert_eq!(CropRect::new(-0.1, 0.0, 1.0, 1.0), None);
        assert_eq!(CropRect::new(0.0, 0.0, 1.1, 1.0), None);
        assert_eq!(CropRect::new(0.0, f32::NAN, 1.0, 1.0), None);
        assert_eq!(CropRect::FULL.pixel_bounds(0, 10), None);
        let sliver = CropRect::new(0.0, 0.0, 0.01, 1.0).expect("thin sliver");
        assert_eq!(
            sliver.pixel_bounds(20, 10),
            None,
            "a crop under 1 pixel has no pixels"
        );
    }

    #[test]
    fn same_image_loads_into_two_views_with_independent_crops() {
        let dir = temp_dir("crops");
        let file = dir.join("sheet.png");
        let mut pixels = Vec::with_capacity(20 * 10 * 4);
        for y in 0..10 {
            for x in 0..20 {
                let pixel = if x < 10 {
                    [220, 40, 40, 255]
                } else if y < 5 {
                    [40, 200, 60, 255]
                } else {
                    [40, 80, 220, 255]
                };
                pixels.extend_from_slice(&pixel);
            }
        }
        // Three coloured regions: left red, right-top green, right-bottom blue.
        {
            let file = std::fs::File::create(&file).expect("png file");
            let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), 20, 10);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .expect("header")
                .write_image_data(&pixels)
                .expect("pixels");
        }
        let source = SheetSource::decode(&file).expect("decode");
        assert_eq!(source.name(), "sheet.png");
        assert_eq!((source.width(), source.height()), (20, 10));

        let left = CropRect::new(0.0, 0.0, 0.5, 1.0).expect("left crop");
        let (width, height, rgba) = source.cropped_pixels(left).expect("left pixels");
        assert_eq!((width, height), (10, 10));
        assert!(
            rgba.as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| *pixel == [220, 40, 40, 255]),
            "left crop keeps the left red region"
        );
        let right_top = CropRect::new(0.5, 0.0, 1.0, 0.5).expect("right top crop");
        let (width, height, rgba) = source.cropped_pixels(right_top).expect("right top pixels");
        assert_eq!((width, height), (10, 5));
        assert!(
            rgba.as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| *pixel == [40, 200, 60, 255]),
            "right top crop keeps the green region"
        );

        let ctx = Context::default();
        let mut sheets = ReferenceSheets::default();
        sheets
            .load_source(&ctx, SheetSlot::Front, &source, left)
            .expect("front crop");
        sheets
            .load_source(&ctx, SheetSlot::Side, &source, right_top)
            .expect("side crop");
        assert_eq!(sheets.name(SheetSlot::Front), Some("sheet.png"));
        assert_eq!(sheets.name(SheetSlot::Side), Some("sheet.png"));
        assert_eq!(sheets.pixel_size(SheetSlot::Front), Some((10, 10)));
        assert_eq!(sheets.pixel_size(SheetSlot::Side), Some((10, 5)));
        let front_texture = sheets.texture_id(SheetSlot::Front).expect("front texture");
        let side_texture = sheets.texture_id(SheetSlot::Side).expect("side texture");
        assert_ne!(
            front_texture, side_texture,
            "each view keeps its own cropped texture"
        );

        // Geometry follows each cropped image shape.
        let (_, _, front_corners) = sheets
            .world_corners(SheetSlot::Front)
            .expect("front corners");
        assert!(
            (front_corners[1].x - 0.5).abs() < 1e-5,
            "square front sheet"
        );
        let (_, _, side_corners) = sheets.world_corners(SheetSlot::Side).expect("side corners");
        assert!((side_corners[0].z - 1.0).abs() < 1e-5, "2:1 side sheet");

        // Replacing the side crop keeps the front crop.
        sheets
            .load_source(&ctx, SheetSlot::Side, &source, CropRect::FULL)
            .expect("full side");
        assert_eq!(sheets.pixel_size(SheetSlot::Front), Some((10, 10)));
        assert_eq!(sheets.pixel_size(SheetSlot::Side), Some((20, 10)));
        let (_, _, side_corners) = sheets.world_corners(SheetSlot::Side).expect("side corners");
        assert!(
            (side_corners[0].z - 1.0).abs() < 1e-5,
            "2:1 full side sheet"
        );

        // A crop with no pixels is refused and leaves the slot unchanged.
        let empty = CropRect {
            left: 0.5,
            right: 0.5,
            ..CropRect::FULL
        };
        let error = sheets
            .load_source(&ctx, SheetSlot::Back, &source, empty)
            .expect_err("empty crop");
        assert!(error.contains("at least one pixel"), "{error}");
        assert_eq!(sheets.name(SheetSlot::Back), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn jpeg_images_load_and_exif_orientation_rotates_them() {
        let dir = temp_dir("jpeg");
        let plain = dir.join("plain.jpg");
        write_jpeg(&plain, None);
        let rotated = dir.join("rotated.jpg");
        write_jpeg(&rotated, Some(6));
        let ctx = Context::default();
        let mut sheets = ReferenceSheets::default();
        sheets
            .load(&ctx, SheetSlot::Side, &plain)
            .expect("plain jpeg");
        let sheet = sheets.sheets[SheetSlot::Side.index()].as_ref().unwrap();
        assert_eq!((sheet.width, sheet.height), (20, 10));
        assert_eq!(sheet.name, "plain.jpg");

        // EXIF orientation 6 is a 90 degree turn, so the sheet shape swaps.
        sheets
            .load(&ctx, SheetSlot::Side, &rotated)
            .expect("rotated jpeg");
        let sheet = sheets.sheets[SheetSlot::Side.index()].as_ref().unwrap();
        assert_eq!((sheet.width, sheet.height), (10, 20));
        assert_eq!(sheet.name, "rotated.jpg");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sheets_stand_on_the_floor_with_image_shape_and_face_the_camera() {
        let dir = temp_dir("quads");
        let wide = dir.join("wide.png");
        write_png(&wide, 20, 10);
        let square = dir.join("square.png");
        write_png(&square, 10, 10);
        let ctx = Context::default();
        let mut sheets = ReferenceSheets {
            height: 2.0,
            ..Default::default()
        };
        sheets.load(&ctx, SheetSlot::Front, &wide).unwrap();
        sheets.load(&ctx, SheetSlot::Side, &square).unwrap();
        sheets.load(&ctx, SheetSlot::Back, &wide).unwrap();
        let rect = Rect::from_min_size(Pos2::ZERO, egui::Vec2::new(800.0, 600.0));

        // From the front only the front sheet shows. Its bottom corners sit on
        // the floor (y = 0) and its width follows the 2:1 image.
        let front = camera(0.0, 0.2);
        let quads = sheets.quads(&front, rect);
        assert_eq!(quads.len(), 1, "only the front sheet faces a front camera");
        let expected = [
            screen_of(&front, rect, Vec3::new(-2.0, 2.0, 0.0)).unwrap(),
            screen_of(&front, rect, Vec3::new(2.0, 2.0, 0.0)).unwrap(),
            screen_of(&front, rect, Vec3::new(2.0, 0.0, 0.0)).unwrap(),
            screen_of(&front, rect, Vec3::new(-2.0, 0.0, 0.0)).unwrap(),
        ];
        for (index, (corner, at)) in quads[0].corners.iter().zip(expected).enumerate() {
            assert!(
                corner.0.distance(at) < 0.01,
                "corner {index}: {:?} vs {at:?}",
                corner.0
            );
        }
        let uvs = [
            Pos2::new(0.0, 0.0),
            Pos2::new(1.0, 0.0),
            Pos2::new(1.0, 1.0),
            Pos2::new(0.0, 1.0),
        ];
        for (index, uv) in uvs.into_iter().enumerate() {
            assert_eq!(quads[0].corners[index].1, uv);
        }
        assert!(
            expected[2].y > expected[0].y,
            "the floor corners sit below the top corners"
        );

        // From the side (+X) only the side sheet shows, unmirrored.
        let side = camera(std::f32::consts::FRAC_PI_2, 0.2);
        let quads = sheets.quads(&side, rect);
        assert_eq!(quads.len(), 1, "only the side sheet faces a side camera");
        for (corner, world) in quads[0].corners.iter().zip([
            Vec3::new(0.0, 2.0, 1.0),
            Vec3::new(0.0, 2.0, -1.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 0.0, 1.0),
        ]) {
            let at = screen_of(&side, rect, world).unwrap();
            assert!(corner.0.distance(at) < 0.01);
        }

        // From behind only the back sheet shows, also unmirrored.
        let back = camera(std::f32::consts::PI, 0.2);
        let quads = sheets.quads(&back, rect);
        assert_eq!(quads.len(), 1, "only the back sheet faces a back camera");
        for (corner, world) in quads[0].corners.iter().zip([
            Vec3::new(2.0, 2.0, 0.0),
            Vec3::new(-2.0, 2.0, 0.0),
            Vec3::new(-2.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
        ]) {
            let at = screen_of(&back, rect, world).unwrap();
            assert!(corner.0.distance(at) < 0.01);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn transparency_maps_percent_to_alpha_and_draws_tinted_sheets() {
        assert_eq!(reference_alpha(0), 255);
        assert_eq!(reference_alpha(50), 128);
        assert_eq!(reference_alpha(100), 0);
        assert_eq!(reference_alpha(200), 0, "values above 100 are invisible");

        let dir = temp_dir("draw");
        let png = dir.join("front.png");
        write_png(&png, 4, 4);
        let ctx = Context::default();
        let mut sheets = ReferenceSheets::default();
        sheets.load(&ctx, SheetSlot::Front, &png).unwrap();
        let camera = camera(0.0, 0.2);
        let rect = Rect::from_min_size(Pos2::ZERO, egui::Vec2::new(640.0, 480.0));
        let texture = sheets.sheets[0].as_ref().unwrap().texture.id();
        let make = |transparency| -> Vec<egui::Shape> {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    egui::Vec2::new(640.0, 480.0),
                )),
                ..egui::RawInput::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                sheets.draw(&ui.painter_at(rect), &camera, rect, transparency);
            });
            output.textures_delta.clear();
            output
                .shapes
                .into_iter()
                .map(|clipped| clipped.shape)
                .collect()
        };
        let mut meshes = Vec::new();
        fn collect(shape: &egui::Shape, out: &mut Vec<egui::epaint::Mesh>) {
            match shape {
                egui::Shape::Mesh(mesh) => out.push(mesh.as_ref().clone()),
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        collect(shape, out);
                    }
                }
                _ => {}
            }
        }
        for shape in &make(25) {
            collect(shape, &mut meshes);
        }
        assert_eq!(meshes.len(), 1, "one textured sheet mesh");
        assert_eq!(meshes[0].texture_id, texture);
        assert_eq!(meshes[0].vertices.len(), 4);
        assert_eq!(meshes[0].indices.len(), 6);
        assert!(
            meshes[0]
                .vertices
                .iter()
                .all(|vertex| vertex.color == Color32::from_white_alpha(191))
        );

        // Fully transparent sheets draw nothing.
        let mut meshes = Vec::new();
        for shape in &make(100) {
            collect(shape, &mut meshes);
        }
        assert!(meshes.is_empty(), "100% transparent draws no sheet");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
