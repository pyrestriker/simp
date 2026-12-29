//! Paint generator recipes onto a Pixel or Vector paint state.
//!
//! Solid recipes keep one flat colour per face region. Stripe and spot
//! patterns evaluate one continuous 3D pattern frame, so their shapes run
//! across face edges instead of stopping at each face.

use super::*;
use crate::mesh::generate::{GENERATOR_COLOR_COUNT, GeneratorPattern, paint_spec};
use crate::mesh::{FaceId, Mesh, triangulate};

/// Subpixel sample offsets in pixel units for antialiased Pixel patterns.
const PIXEL_PATTERN_SAMPLES: [(f32, f32); 4] =
    [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)];
/// Sides of the polygon that approximates a round spot in Vector mode.
const SPOT_SIDES: usize = 32;
/// Smallest Vector polygon area in UV units; smaller slivers are skipped.
const MIN_POLYGON_AREA: f32 = 1e-6;
/// Bands per normalized axis span for the stripe pattern.
const STRIPE_BANDS: f32 = 6.0;
/// Stripe band direction weights before scaling by [`STRIPE_BANDS`].
const STRIPE_WEIGHTS: Vec3 = Vec3::new(0.75, 0.2, 0.25);
/// Grid cells per normalized axis span for the spot pattern.
const SPOT_GRID: f32 = 3.0;
/// Spot radius in grid-cell units.
const SPOT_RADIUS: f32 = 0.34;
/// Spot centres stay inside this margin of their grid cell. With the jitter
/// span below, the smallest centre distance is 0.72, which keeps spots from
/// overlapping (two radii are 0.68) and keeps each spot inside its cell.
const SPOT_CENTER_MARGIN: f32 = 0.36;
const SPOT_CENTER_SPAN: f32 = 0.28;

type UvTriangle = [[f32; 2]; 3];
type PositionTriangle = [Vec3; 3];
type PatternOverlay =
    fn(&PatternFrame, &PositionTriangle, &UvTriangle, [u8; 3], &mut Vec<ShapeInput>);

/// Triangulate one generated face and keep matching 3D positions and UVs.
fn face_triangles(
    mesh: &Mesh,
    face_index: usize,
    uvs: &[[f32; 2]],
) -> Vec<(PositionTriangle, UvTriangle)> {
    let points = mesh.face_positions(FaceId::new(face_index as u32));
    if points.len() < 3 || uvs.len() != points.len() {
        return Vec::new();
    }
    let corners: Vec<u32> = (0..points.len() as u32).collect();
    let mut tris = Vec::new();
    if triangulate::triangulate_into(&points, &corners, &mut tris).is_err() {
        return Vec::new();
    }
    tris.into_iter()
        .map(|tri| {
            let [a, b, c] = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            ([points[a], points[b], points[c]], [uvs[a], uvs[b], uvs[c]])
        })
        .collect()
}

fn polygon_shape(points: Vec<[f32; 2]>, color: [u8; 3]) -> ShapeInput {
    ShapeInput {
        kind: ShapeKind::Polygon { points },
        fill: Fill::Solid(Value::Color(color)),
        opacity: 1.0,
    }
}

fn same_uv(a: [f32; 2], b: [f32; 2]) -> bool {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    dx * dx + dy * dy <= 1e-10
}

/// Clamp, de-duplicate and validate a UV polygon before it becomes a shape.
fn clean_polygon(points: Vec<[f32; 2]>) -> Option<Vec<[f32; 2]>> {
    let mut out: Vec<[f32; 2]> = Vec::with_capacity(points.len());
    for point in points {
        if !point[0].is_finite() || !point[1].is_finite() {
            continue;
        }
        let point = [point[0].clamp(0.0, 1.0), point[1].clamp(0.0, 1.0)];
        if out.last().is_some_and(|last| same_uv(*last, point)) {
            continue;
        }
        out.push(point);
    }
    while out.len() > 1 && same_uv(out[0], out[out.len() - 1]) {
        out.pop();
    }
    // Drop collinear corners so tiny clipped edges stay friendly to the
    // Vector validator's fixed-point intersection tolerance.
    loop {
        if out.len() < 3 {
            break;
        }
        let mut removed = false;
        for index in 0..out.len() {
            let prev = out[(index + out.len() - 1) % out.len()];
            let current = out[index];
            let next = out[(index + 1) % out.len()];
            let cross = (current[0] - prev[0]) * (next[1] - current[1])
                - (current[1] - prev[1]) * (next[0] - current[0]);
            if cross.abs() <= 1e-6 {
                out.remove(index);
                removed = true;
                break;
            }
        }
        if !removed {
            break;
        }
    }
    if out.len() < 3 {
        return None;
    }
    let mut area = 0.0f32;
    for index in 0..out.len() {
        let a = out[index];
        let b = out[(index + 1) % out.len()];
        area += a[0] * b[1] - b[0] * a[1];
    }
    if area.abs() * 0.5 <= MIN_POLYGON_AREA {
        return None;
    }
    Some(out)
}

/// Clip a UV polygon against `track >= limit` or `track <= limit`.
fn clip_tracked(poly: &mut Vec<(Vec2, f32)>, limit: f32, keep_above: bool) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let inside = |value: f32| {
        if keep_above {
            value >= limit
        } else {
            value <= limit
        }
    };
    let mut out = Vec::with_capacity(poly.len() + 1);
    for index in 0..poly.len() {
        let (a, sa) = poly[index];
        let (b, sb) = poly[(index + 1) % poly.len()];
        let inside_a = inside(sa);
        let inside_b = inside(sb);
        if inside_a {
            out.push((a, sa));
        }
        if inside_a != inside_b {
            let span = sb - sa;
            if span.abs() > 1e-12 {
                let t = ((limit - sa) / span).clamp(0.0, 1.0);
                out.push((a + (b - a) * t, limit));
            }
        }
    }
    *poly = out;
    poly.len() >= 3
}

/// Clip one 3D face triangle to each stripe band and map the pieces to UV.
/// Primary-coloured bands are skipped because the primary face polygon stays
/// underneath as an opaque base for antialiased pattern edges.
fn append_stripe_triangles(
    frame: &PatternFrame,
    positions: &PositionTriangle,
    uvs: &UvTriangle,
    primary: [u8; 3],
    inputs: &mut Vec<ShapeInput>,
) {
    let values = positions.map(|point| frame.stripe_coordinate(frame.normalized(point)));
    let min = values[0].min(values[1]).min(values[2]);
    let max = values[0].max(values[1]).max(values[2]);
    let first = min.floor() as i32;
    let last = max.floor() as i32;
    for band in first..=last {
        let color = frame.stripe_color(band);
        if color == primary {
            continue;
        }
        let mut poly: Vec<(Vec2, f32)> = (0..3)
            .map(|index| (Vec2::from_array(uvs[index]), values[index]))
            .collect();
        if !clip_tracked(&mut poly, band as f32, true) {
            continue;
        }
        if !clip_tracked(&mut poly, band as f32 + 1.0, false) {
            continue;
        }
        let points: Vec<[f32; 2]> = poly.iter().map(|(uv, _)| [uv.x, uv.y]).collect();
        if let Some(points) = clean_polygon(points) {
            inputs.push(polygon_shape(points, color));
        }
    }
}

/// Intersect one 3D face triangle with one round spot and map it to UV.
///
/// The spot is a round disc on the triangle plane, built in the normalized 3D
/// frame shared by all faces. The result is clipped to the face triangle and
/// approximated with [`SPOT_SIDES`] sides so it stays a simple Vector polygon.
fn clip_spot_to_triangle(
    positions: &[Vec3; 3],
    uvs: &UvTriangle,
    center: Vec3,
    radius: f32,
) -> Option<Vec<[f32; 2]>> {
    let edge1 = positions[1] - positions[0];
    let edge2 = positions[2] - positions[0];
    let normal = edge1.cross(edge2);
    let normal_length = normal.length();
    if normal_length < 1e-12 {
        return None;
    }
    let normal = normal / normal_length;
    let plane_distance = (center - positions[0]).dot(normal);
    let radius_squared = radius * radius - plane_distance * plane_distance;
    if radius_squared <= 1e-12 {
        return None;
    }
    // The sphere cuts this triangle plane in a circle smaller than the full
    // radius when the spot centre is off the plane.
    let plane_radius = radius_squared.sqrt();
    let reference = if normal.x.abs() < 0.9 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let axis_u = normal.cross(reference).normalize();
    let axis_v = normal.cross(axis_u);
    let project = |point: Vec3| {
        let relative = point - center;
        Vec2::new(relative.dot(axis_u), relative.dot(axis_v))
    };
    let q0 = project(positions[0]);
    let q1 = project(positions[1]);
    let q2 = project(positions[2]);
    let mut poly = vec![(q0, 0.0), (q1, 0.0), (q2, 0.0)];
    // Inscribed regular polygon: all corners lie on the true spot circle.
    let limit = plane_radius * (std::f32::consts::PI / SPOT_SIDES as f32).cos();
    for side in 0..SPOT_SIDES {
        let angle = side as f32 * std::f32::consts::TAU / SPOT_SIDES as f32;
        let direction = Vec2::new(angle.cos(), angle.sin());
        for (point, track) in &mut poly {
            *track = point.dot(direction);
        }
        if !clip_tracked(&mut poly, limit, false) {
            return None;
        }
    }
    let span1 = q1 - q0;
    let span2 = q2 - q0;
    let denom = span1.x * span2.y - span1.y * span2.x;
    if denom.abs() < 1e-16 {
        return None;
    }
    let uv0 = Vec2::from_array(uvs[0]);
    let uv1 = Vec2::from_array(uvs[1]);
    let uv2 = Vec2::from_array(uvs[2]);
    let mut out = Vec::with_capacity(poly.len());
    for (point, _) in poly {
        let relative = point - q0;
        let weight_b = (relative.x * span2.y - relative.y * span2.x) / denom;
        let weight_c = (span1.x * relative.y - span1.y * relative.x) / denom;
        let weight_a = 1.0 - weight_b - weight_c;
        let uv = uv0 * weight_a + uv1 * weight_b + uv2 * weight_c;
        out.push([uv.x, uv.y]);
    }
    clean_polygon(out)
}

/// Add spot overlay polygons for one primary face triangle. Spots stay inside
/// their grid cell, so only cells under the triangle bounds can reach it.
fn append_spot_triangles(
    frame: &PatternFrame,
    positions: &PositionTriangle,
    uvs: &UvTriangle,
    primary: [u8; 3],
    inputs: &mut Vec<ShapeInput>,
) {
    let normalized = positions.map(|point| frame.normalized(point));
    let min = normalized[0].min(normalized[1]).min(normalized[2]);
    let max = normalized[0].max(normalized[1]).max(normalized[2]);
    let (first, last) = frame.spot_cells(min, max);
    let radius = frame.spot_radius();
    for x in first[0]..=last[0] {
        for y in first[1]..=last[1] {
            for z in first[2]..=last[2] {
                let (center, color) = frame.spot_at([x, y, z]);
                if color == primary {
                    continue;
                }
                if let Some(points) = clip_spot_to_triangle(&normalized, uvs, center, radius) {
                    inputs.push(polygon_shape(points, color));
                }
            }
        }
    }
}

/// Pattern state in the generated shape's own coordinates.
///
/// The frame fixes the mesh bounds, face regions and pattern settings. Pattern
/// colours are evaluated at any 3D surface point, so they continue across face
/// edges and do not depend on where the generated shape is placed.
struct PatternFrame {
    min: Vec3,
    size: Vec3,
    colors: [[u8; 3]; GENERATOR_COLOR_COUNT],
    pattern: GeneratorPattern,
    base: Vec<u8>,
}

impl PatternFrame {
    fn new(
        mesh: &Mesh,
        kind: &str,
        colors: &[[u8; 3]],
        pattern: GeneratorPattern,
    ) -> Result<Self, String> {
        if colors.len() != GENERATOR_COLOR_COUNT {
            return Err(format!(
                "generator paint needs {GENERATOR_COLOR_COUNT} colours, got {}",
                colors.len()
            ));
        }
        let spec = paint_spec(kind);
        if !spec.has_pattern(pattern) {
            return Err(format!(
                "{kind} paint pattern must be one of: {}",
                spec.patterns
                    .iter()
                    .map(|pattern| pattern.name())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let colors: [[u8; 3]; GENERATOR_COLOR_COUNT] = std::array::from_fn(|index| colors[index]);
        let Some((min, max)) = mesh.bounds() else {
            return Ok(Self {
                min: Vec3::ZERO,
                size: Vec3::ONE,
                colors,
                pattern,
                base: Vec::new(),
            });
        };
        let size = (max - min).max(Vec3::splat(1e-5));
        let mut base = Vec::with_capacity(mesh.face_count());
        for index in 0..mesh.face_count() {
            let face = FaceId::new(index as u32);
            base.push(spec.face_base(mesh.face_centroid(face), mesh.face_normal(face), min, size));
        }
        Ok(Self {
            min,
            size,
            colors,
            pattern,
            base,
        })
    }

    fn face_count(&self) -> usize {
        self.base.len()
    }

    /// Recipe colour index of a face: 0 primary, 1 secondary, 2 accent.
    fn base(&self, face: usize) -> u8 {
        self.base[face]
    }

    fn colors(&self) -> [[u8; 3]; GENERATOR_COLOR_COUNT] {
        self.colors
    }

    fn pattern(&self) -> GeneratorPattern {
        self.pattern
    }

    /// Normalized shape coordinates for a point in the generated mesh.
    fn normalized(&self, point: Vec3) -> Vec3 {
        ((point - self.min) / self.size).clamp(Vec3::ZERO, Vec3::ONE)
    }

    /// Continuous stripe coordinate; band boundaries sit at integer values.
    fn stripe_coordinate(&self, normalized: Vec3) -> f32 {
        normalized.dot(STRIPE_WEIGHTS) * STRIPE_BANDS
    }

    fn stripe_color(&self, band: i32) -> [u8; 3] {
        if band.rem_euclid(4) == 0 {
            self.colors[2]
        } else if band.rem_euclid(2) == 0 {
            self.colors[1]
        } else {
            self.colors[0]
        }
    }

    fn spot_cells(&self, min: Vec3, max: Vec3) -> ([i32; 3], [i32; 3]) {
        (spot_cell(min * SPOT_GRID), spot_cell(max * SPOT_GRID))
    }

    fn spot_radius(&self) -> f32 {
        SPOT_RADIUS / SPOT_GRID
    }

    /// Spot centre in normalized shape coordinates and its recipe colour.
    fn spot_at(&self, cell: [i32; 3]) -> (Vec3, [u8; 3]) {
        let hash = mix_u32(
            (cell[0] as u32).wrapping_mul(73_856_093)
                ^ (cell[1] as u32).wrapping_mul(19_349_663).rotate_left(7)
                ^ (cell[2] as u32).wrapping_mul(83_492_791).rotate_left(13),
        );
        let jitter = |shift: u32| ((hash >> shift) & 0xff) as f32 / 255.0;
        let center = Vec3::new(
            cell[0] as f32 + SPOT_CENTER_MARGIN + jitter(0) * SPOT_CENTER_SPAN,
            cell[1] as f32 + SPOT_CENTER_MARGIN + jitter(8) * SPOT_CENTER_SPAN,
            cell[2] as f32 + SPOT_CENTER_MARGIN + jitter(16) * SPOT_CENTER_SPAN,
        );
        let color = if (hash >> 24) & 1 == 0 {
            self.colors[2]
        } else {
            self.colors[1]
        };
        (center / SPOT_GRID, color)
    }

    /// Pattern colour for a primary-region point at a 3D shape position.
    fn primary_color_at(&self, point: Vec3) -> [u8; 3] {
        let normalized = self.normalized(point);
        match self.pattern {
            GeneratorPattern::Solid => self.colors[0],
            GeneratorPattern::Stripes => {
                let band = self.stripe_coordinate(normalized).floor() as i32;
                self.stripe_color(band)
            }
            GeneratorPattern::Spots => {
                let cell = spot_cell(normalized * SPOT_GRID);
                let (center, color) = self.spot_at(cell);
                if (normalized - center).length() <= self.spot_radius() {
                    color
                } else {
                    self.colors[0]
                }
            }
        }
    }
}

fn mix_u32(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^ (value >> 16)
}

fn spot_cell(scaled: Vec3) -> [i32; 3] {
    [
        scaled.x.floor() as i32,
        scaled.y.floor() as i32,
        scaled.z.floor() as i32,
    ]
}

impl Paint {
    /// Paint a generator recipe onto faces starting at `face_start`.
    ///
    /// `mesh` is the generated shape in its own coordinates; `face_start` maps
    /// its faces into this paint's UV layout. The paint state must be unwrapped
    /// and active. Solid recipes paint each face region flat. Stripe and spot
    /// patterns sample the shared 3D pattern across face edges: Pixel mode
    /// rasterizes the pattern per texel with antialiasing, and Vector mode adds
    /// clipped stripe or round-spot polygons. Existing paint on earlier faces
    /// stays unchanged.
    pub fn paint_generator_faces(
        &mut self,
        mesh: &Mesh,
        face_start: usize,
        kind: &str,
        colors: &[[u8; 3]],
        pattern: GeneratorPattern,
    ) -> Result<usize, String> {
        if !self.is_active() {
            return Err("there are no paint layers; run paint.unwrap first".into());
        }
        let frame = PatternFrame::new(mesh, kind, colors, pattern)?;
        let face_count = frame.face_count();
        if face_count == 0 {
            return Ok(0);
        }
        let face_end = face_start
            .checked_add(face_count)
            .ok_or_else(|| "generator paint face range overflow".to_string())?;
        if face_end > self.uv.faces.len() {
            return Err("generator paint face range is outside the UV layout".into());
        }
        match self.mode {
            PaintMode::Vector => self.paint_generator_vector(&frame, mesh, face_start),
            PaintMode::Pixel => self.paint_generator_pixel(&frame, mesh, face_start, face_count),
            PaintMode::Unset => Err("paint mode must be pixel or vector".into()),
        }
    }

    fn paint_generator_vector(
        &mut self,
        frame: &PatternFrame,
        mesh: &Mesh,
        face_start: usize,
    ) -> Result<usize, String> {
        let colors = frame.colors();
        let face_count = frame.face_count();
        let mut inputs = Vec::new();
        for offset in 0..face_count {
            let uvs = &self.uv.faces[face_start + offset];
            let color = colors[frame.base(offset) as usize];
            for (_, uv) in face_triangles(mesh, offset, uvs) {
                inputs.push(polygon_shape(uv.to_vec(), color));
            }
        }
        // Pattern overlays go after all base polygons so they sit on an opaque
        // face colour whose edges antialias cleanly.
        let append_pattern: Option<PatternOverlay> = match frame.pattern() {
            GeneratorPattern::Stripes => Some(append_stripe_triangles as PatternOverlay),
            GeneratorPattern::Spots => Some(append_spot_triangles),
            GeneratorPattern::Solid => None,
        };
        if let Some(append_pattern) = append_pattern {
            for offset in 0..face_count {
                if frame.base(offset) != 0 {
                    continue;
                }
                let uvs = &self.uv.faces[face_start + offset];
                for (positions, uv) in face_triangles(mesh, offset, uvs) {
                    append_pattern(frame, &positions, &uv, colors[0], &mut inputs);
                }
            }
        }
        if inputs.is_empty() {
            return Ok(0);
        }
        let added = self.vector.add_shapes(Channel::Base, 0, &inputs)?;
        Ok(added.len())
    }

    fn paint_generator_pixel(
        &mut self,
        frame: &PatternFrame,
        mesh: &Mesh,
        face_start: usize,
        face_count: usize,
    ) -> Result<usize, String> {
        let resolution = self.resolution;
        let res = resolution as usize;
        let res_f = resolution as f32;
        let faces = &self.uv.faces[face_start..face_start + face_count];
        let coverage = &self.coverage;
        let layer = &mut self.channels[Channel::Base.index()].layers[0];
        let was_empty = layer.is_empty();
        let mut painted = layer.painted;
        let pixels = layer.writable(resolution);
        let mut changed = 0usize;
        let subpixel_step = 0.25 / res_f;
        let colors = frame.colors();
        let patterned = frame.pattern() != GeneratorPattern::Solid;
        let mut write_pixel = |x: usize, y: usize, color: [u8; 3]| {
            let index = y * res + x;
            let target = [color[0], color[1], color[2], 255];
            let at = index * 4;
            if pixels[at..at + 4] != target {
                if pixels[at + 3] == 0 {
                    painted += 1;
                }
                pixels[at..at + 4].copy_from_slice(&target);
                changed += 1;
            }
        };
        for (offset, face_uv) in faces.iter().enumerate() {
            let base = frame.base(offset);
            let smooth_face = patterned && base == 0;
            let flat_color = colors[base as usize];
            let triangles = face_triangles(mesh, offset, face_uv);
            let mut marked = false;
            for (positions, uv_tri) in &triangles {
                let [a, b, c] = *uv_tri;
                let min_x = (a[0].min(b[0]).min(c[0]) * res_f).floor().max(0.0) as i32;
                let max_x = (a[0].max(b[0]).max(c[0]) * res_f).ceil().min(res_f - 1.0) as i32;
                let min_y = (a[1].min(b[1]).min(c[1]) * res_f).floor().max(0.0) as i32;
                let max_y = (a[1].max(b[1]).max(c[1]) * res_f).ceil().min(res_f - 1.0) as i32;
                let denom = edge2(a, b, c);
                if min_x > max_x || min_y > max_y || denom.abs() < 1e-12 {
                    continue;
                }
                for y in min_y..=max_y {
                    for x in min_x..=max_x {
                        let p = [(x as f32 + 0.5) / res_f, (y as f32 + 0.5) / res_f];
                        let w0 = edge2(b, c, p) / denom;
                        let w1 = edge2(c, a, p) / denom;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < -1e-5 || w1 < -1e-5 || w2 < -1e-5 {
                            continue;
                        }
                        let index = y as usize * res + x as usize;
                        if coverage[index] == 0 {
                            continue;
                        }
                        let color = if smooth_face {
                            let mut sum = [0u32; 3];
                            for (dx, dy) in PIXEL_PATTERN_SAMPLES {
                                let sample = [p[0] + dx * subpixel_step, p[1] + dy * subpixel_step];
                                let s0 = edge2(b, c, sample) / denom;
                                let s1 = edge2(c, a, sample) / denom;
                                let s2 = 1.0 - s0 - s1;
                                let point =
                                    positions[0] * s0 + positions[1] * s1 + positions[2] * s2;
                                let rgb = frame.primary_color_at(point);
                                sum[0] += rgb[0] as u32;
                                sum[1] += rgb[1] as u32;
                                sum[2] += rgb[2] as u32;
                            }
                            let samples = PIXEL_PATTERN_SAMPLES.len() as u32;
                            [
                                ((sum[0] + samples / 2) / samples) as u8,
                                ((sum[1] + samples / 2) / samples) as u8,
                                ((sum[2] + samples / 2) / samples) as u8,
                            ]
                        } else {
                            flat_color
                        };
                        write_pixel(x as usize, y as usize, color);
                        marked = true;
                    }
                }
            }
            if !marked {
                let Some((positions, uv_tri)) = triangles.first() else {
                    continue;
                };
                let [a, b, c] = *uv_tri;
                let cx = (a[0] + b[0] + c[0]) / 3.0;
                let cy = (a[1] + b[1] + c[1]) / 3.0;
                let x = (cx * res_f).floor().clamp(0.0, res_f - 1.0) as usize;
                let y = (cy * res_f).floor().clamp(0.0, res_f - 1.0) as usize;
                if coverage[y * res + x] == 0 {
                    continue;
                }
                let centroid = (positions[0] + positions[1] + positions[2]) / 3.0;
                let color = if smooth_face {
                    frame.primary_color_at(centroid)
                } else {
                    flat_color
                };
                write_pixel(x, y, color);
            }
        }
        drop(write_pixel);
        layer.finish_edit(was_empty, changed, painted);
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::mesh::generate::{KINDS, PolyCount, generate_asset, paint_spec};
    use crate::mesh::{FaceId, VertId};
    use crate::paint::vector::{MAX_SHAPES_PER_DOCUMENT, MAX_SHAPES_PER_LAYER};

    const TEST_COLORS: [[u8; 3]; 3] = [[20, 40, 200], [30, 180, 60], [230, 40, 30]];

    fn point_in_polygon(point: [f32; 2], polygon: &[[f32; 2]]) -> bool {
        let mut winding = 0i32;
        for index in 0..polygon.len() {
            let a = polygon[index];
            let b = polygon[(index + 1) % polygon.len()];
            let cross = (b[0] - a[0]) * (point[1] - a[1]) - (point[0] - a[0]) * (b[1] - a[1]);
            if a[1] <= point[1] {
                if b[1] > point[1] && cross > 0.0 {
                    winding += 1;
                }
            } else if b[1] <= point[1] && cross < 0.0 {
                winding -= 1;
            }
        }
        winding != 0
    }

    fn paint_pattern(
        kind: &str,
        seed: u32,
        poly: PolyCount,
        mode: PaintMode,
        resolution: u32,
        pattern: GeneratorPattern,
    ) -> (Mesh, Paint) {
        let asset = generate_asset(kind, seed, 1.0, poly).expect("generated asset");
        let mut paint =
            Paint::unwrap_mode(&asset.mesh, resolution, mode).expect("unwrap generated paint");
        paint
            .paint_generator_faces(&asset.mesh, 0, kind, &TEST_COLORS, pattern)
            .expect("paint generated pattern");
        paint.validate(&asset.mesh).expect("valid generated paint");
        (asset.mesh, paint)
    }

    fn faces_with_multiple_palette_colors(
        paint: &Paint,
        composite: &[u8],
        frame: &PatternFrame,
    ) -> usize {
        let res = paint.resolution() as usize;
        let mut multiple = 0usize;
        for (face_index, face) in paint.uv().faces.iter().enumerate() {
            if frame.base(face_index) != 0 {
                continue;
            }
            let min_x = (face.iter().map(|uv| uv[0]).fold(f32::INFINITY, f32::min) * res as f32)
                .floor()
                .max(0.0) as usize;
            let max_x = (face
                .iter()
                .map(|uv| uv[0])
                .fold(f32::NEG_INFINITY, f32::max)
                * res as f32)
                .ceil()
                .min(res as f32 - 1.0) as usize;
            let min_y = (face.iter().map(|uv| uv[1]).fold(f32::INFINITY, f32::min) * res as f32)
                .floor()
                .max(0.0) as usize;
            let max_y = (face
                .iter()
                .map(|uv| uv[1])
                .fold(f32::NEG_INFINITY, f32::max)
                * res as f32)
                .ceil()
                .min(res as f32 - 1.0) as usize;
            let mut seen: Vec<[u8; 3]> = Vec::new();
            for y in min_y..=max_y {
                for x in min_x..=max_x {
                    let index = y * res + x;
                    if paint.coverage()[index] == 0 {
                        continue;
                    }
                    let center = [(x as f32 + 0.5) / res as f32, (y as f32 + 0.5) / res as f32];
                    if !point_in_polygon(center, face) {
                        continue;
                    }
                    let at = index * 4;
                    let rgb = [composite[at], composite[at + 1], composite[at + 2]];
                    if TEST_COLORS.contains(&rgb) && !seen.contains(&rgb) {
                        seen.push(rgb);
                    }
                }
            }
            if seen.len() > 1 {
                multiple += 1;
            }
        }
        multiple
    }

    fn blended_covered_pixels(paint: &Paint, composite: &[u8]) -> usize {
        paint
            .coverage()
            .iter()
            .enumerate()
            .filter(|(_, covered)| **covered != 0)
            .filter(|(index, _)| {
                let at = index * 4;
                let rgb = [composite[at], composite[at + 1], composite[at + 2]];
                !TEST_COLORS.contains(&rgb)
            })
            .count()
    }

    #[test]
    fn stripe_and_spot_patterns_paint_smooth_shapes_across_faces() {
        for pattern in [GeneratorPattern::Stripes, GeneratorPattern::Spots] {
            for mode in [PaintMode::Pixel, PaintMode::Vector] {
                let (mesh, paint) =
                    paint_pattern("mushroom", 3, PolyCount::Low, mode, 256, pattern);
                let frame = PatternFrame::new(&mesh, "mushroom", &TEST_COLORS, pattern)
                    .expect("pattern frame");
                let composite = paint.composite(Channel::Base);
                let multiple = faces_with_multiple_palette_colors(&paint, &composite, &frame);
                assert!(
                    multiple > 0,
                    "{pattern:?} {mode:?}: no primary face spans more than one colour"
                );
                let palette: Vec<[u8; 3]> = TEST_COLORS
                    .iter()
                    .copied()
                    .filter(|color| {
                        paint.coverage().iter().enumerate().any(|(index, covered)| {
                            if *covered == 0 {
                                return false;
                            }
                            let at = index * 4;
                            &[composite[at], composite[at + 1], composite[at + 2]] == color
                        })
                    })
                    .collect();
                assert!(
                    palette.contains(&TEST_COLORS[0]),
                    "{pattern:?} {mode:?}: primary colour is missing"
                );
                assert!(
                    palette.len() >= 2,
                    "{pattern:?} {mode:?}: pattern colours are missing"
                );
                if pattern == GeneratorPattern::Stripes {
                    assert!(
                        palette.len() == 3,
                        "{mode:?} stripes should use primary, secondary and accent colours"
                    );
                }
                assert!(
                    blended_covered_pixels(&paint, &composite) > 0,
                    "{pattern:?} {mode:?}: pattern edges are not antialiased"
                );
                if mode == PaintMode::Vector {
                    let shapes = paint
                        .vector_source()
                        .shapes(Channel::Base, 0)
                        .expect("base shapes");
                    assert!(
                        shapes.len() > mesh.triangle_count(),
                        "{pattern:?}: clipped pattern shapes should add to the flat face polygons"
                    );
                    let max_points = shapes
                        .iter()
                        .filter_map(|shape| match &shape.kind {
                            ShapeKind::Polygon { points } => Some(points.len()),
                            _ => None,
                        })
                        .max()
                        .unwrap_or(0);
                    if pattern == GeneratorPattern::Spots {
                        assert!(
                            max_points >= 8,
                            "round spot shapes should have a smooth outline, got {max_points} points"
                        );
                    } else {
                        assert!(
                            max_points >= 4,
                            "clipped stripe shapes should have 4 or more points"
                        );
                    }
                }
            }
        }
    }

    fn sample_texel(paint: &Paint, composite: &[u8], uv: [f32; 2]) -> Option<[u8; 3]> {
        let res = paint.resolution() as usize;
        let x = ((uv[0] * res as f32).floor() as isize).clamp(0, res as isize - 1) as usize;
        let y = ((uv[1] * res as f32).floor() as isize).clamp(0, res as isize - 1) as usize;
        let index = y * res + x;
        if paint.coverage()[index] == 0 {
            return None;
        }
        let at = index * 4;
        Some([composite[at], composite[at + 1], composite[at + 2]])
    }

    /// Count primary-face shared edges where a visible pattern colour crosses
    /// the edge and both faces sample that same colour just inside the edge.
    fn continuous_edge_hits(
        mesh: &Mesh,
        paint: &Paint,
        composite: &[u8],
        frame: &PatternFrame,
    ) -> usize {
        let mut edges: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
        for face in 0..mesh.face_count() {
            if frame.base(face) != 0 {
                continue;
            }
            let verts = mesh.face_verts(FaceId::new(face as u32));
            for index in 0..verts.len() {
                let a = verts[index].raw();
                let b = verts[(index + 1) % verts.len()].raw();
                let key = if a < b { (a, b) } else { (b, a) };
                let incident = edges.entry(key).or_default();
                if !incident.contains(&face) {
                    incident.push(face);
                }
            }
        }
        let mut hits = 0usize;
        for ((a, b), incident) in edges {
            if incident.len() != 2 {
                continue;
            }
            let (face_a, face_b) = (incident[0], incident[1]);
            let edge_mid = (mesh.position(VertId::new(a)) + mesh.position(VertId::new(b))) * 0.5;
            let expected = frame.primary_color_at(edge_mid);
            if expected == TEST_COLORS[0] {
                continue;
            }
            let face_a_id = FaceId::new(face_a as u32);
            let face_b_id = FaceId::new(face_b as u32);
            let centroid_a = mesh.face_centroid(face_a_id);
            let centroid_b = mesh.face_centroid(face_b_id);
            for fraction in [0.10f32, 0.16, 0.24] {
                let point_a = edge_mid.lerp(centroid_a, fraction);
                let point_b = edge_mid.lerp(centroid_b, fraction);
                if frame.primary_color_at(point_a) != expected
                    || frame.primary_color_at(point_b) != expected
                {
                    continue;
                }
                let (Some(uv_a), Some(uv_b)) = (
                    paint.uv_at_point(mesh, face_a_id, point_a),
                    paint.uv_at_point(mesh, face_b_id, point_b),
                ) else {
                    continue;
                };
                if sample_texel(paint, composite, uv_a) == Some(expected)
                    && sample_texel(paint, composite, uv_b) == Some(expected)
                {
                    hits += 1;
                    break;
                }
            }
        }
        hits
    }

    #[test]
    fn pixel_and_vector_patterns_match_and_continue_across_edges() {
        for pattern in [GeneratorPattern::Stripes, GeneratorPattern::Spots] {
            let (mesh, pixel) = paint_pattern(
                "mushroom",
                3,
                PolyCount::Low,
                PaintMode::Pixel,
                256,
                pattern,
            );
            let (_, vector) = paint_pattern(
                "mushroom",
                3,
                PolyCount::Low,
                PaintMode::Vector,
                256,
                pattern,
            );
            assert_eq!(
                pixel.uv(),
                vector.uv(),
                "both modes share the unwrap layout"
            );
            let frame = PatternFrame::new(&mesh, "mushroom", &TEST_COLORS, pattern).expect("frame");
            let pixel_composite = pixel.composite(Channel::Base);
            let vector_composite = vector.composite(Channel::Base);
            let mut exact = 0usize;
            for (index, covered) in pixel.coverage().iter().enumerate() {
                if *covered == 0 {
                    continue;
                }
                let at = index * 4;
                let pixel_rgb = [
                    pixel_composite[at],
                    pixel_composite[at + 1],
                    pixel_composite[at + 2],
                ];
                let vector_rgb = [
                    vector_composite[at],
                    vector_composite[at + 1],
                    vector_composite[at + 2],
                ];
                if TEST_COLORS.contains(&pixel_rgb) && TEST_COLORS.contains(&vector_rgb) {
                    exact += 1;
                    assert_eq!(
                        pixel_rgb, vector_rgb,
                        "{pattern:?}: Pixel and Vector disagree at texel {index}"
                    );
                }
            }
            assert!(exact > 100, "{pattern:?}: too few pure pattern texels");
            let pixel_hits = continuous_edge_hits(&mesh, &pixel, &pixel_composite, &frame);
            let vector_hits = continuous_edge_hits(&mesh, &vector, &vector_composite, &frame);
            assert!(
                pixel_hits > 0,
                "{pattern:?}: Pixel mode does not continue a pattern shape across a face edge"
            );
            assert!(
                vector_hits > 0,
                "{pattern:?}: Vector mode does not continue a pattern shape across a face edge"
            );
        }
    }

    #[test]
    fn vector_patterns_keep_solid_colour_across_face_edges() {
        for pattern in [GeneratorPattern::Stripes, GeneratorPattern::Spots] {
            let (_, pixel) = paint_pattern(
                "mushroom",
                3,
                PolyCount::Low,
                PaintMode::Pixel,
                256,
                pattern,
            );
            let (_, vector) = paint_pattern(
                "mushroom",
                3,
                PolyCount::Low,
                PaintMode::Vector,
                256,
                pattern,
            );
            assert_eq!(pixel.uv(), vector.uv());
            let res = pixel.resolution() as usize;
            let pixel_composite = pixel.composite(Channel::Base);
            let vector_composite = vector.composite(Channel::Base);
            let rgb_at = |composite: &[u8], x: usize, y: usize| {
                let at = (y * res + x) * 4;
                [composite[at], composite[at + 1], composite[at + 2]]
            };
            let step = 1.0 / res as f32;
            let chart_masks = rasterize_coverage_and_samples(vector.uv(), res as u32)
                .expect("sample coverage")
                .1;
            let shapes = vector
                .vector_source()
                .shapes(Channel::Base, 0)
                .expect("layer shapes");
            let mut solid = 0usize;
            for y in 1..res - 1 {
                for x in 1..res - 1 {
                    if pixel.coverage()[y * res + x] == 0 {
                        continue;
                    }
                    let color = rgb_at(&pixel_composite, x, y);
                    if !TEST_COLORS.contains(&color) {
                        continue;
                    }
                    let patch_solid = (-1i32..=1).all(|dy| {
                        (-1i32..=1).all(|dx| {
                            let px = (x as i32 + dx) as usize;
                            let py = (y as i32 + dy) as usize;
                            pixel.coverage()[py * res + px] == 0
                                || rgb_at(&pixel_composite, px, py) == color
                        })
                    });
                    if !patch_solid {
                        continue;
                    }
                    solid += 1;
                    let vector_color = rgb_at(&vector_composite, x, y);
                    if vector_color == color {
                        continue;
                    }
                    // A texel can blend legitimately where the Vector shapes
                    // hold different colours (pattern edges, creases, spot
                    // polygon edges). If every 4x4 subsample inside the UV
                    // chart has the same topmost Vector colour, the texel must
                    // be exactly that colour: a blend then means a seam.
                    let chart_mask = chart_masks[y * res + x];
                    let center = [(x as f32 + 0.5) * step, (y as f32 + 0.5) * step];
                    let mut expected_solid = chart_mask != 0;
                    let mut bits = chart_mask;
                    while bits != 0 && expected_solid {
                        let sample = bits.trailing_zeros() as usize;
                        let sx = sample % 4;
                        let sy = sample / 4;
                        let point = [
                            center[0] + vector::SAMPLE_OFFSETS[sx] * step,
                            center[1] + vector::SAMPLE_OFFSETS[sy] * step,
                        ];
                        let mut top = None;
                        for shape in shapes {
                            if shape.kind.contains(point) {
                                top = Some(shape.fill_rgb(point));
                            }
                        }
                        let Some(top) = top else {
                            panic!(
                                "{pattern:?}: UV chart sample in texel ({x}, {y}) has no Vector shape"
                            );
                        };
                        if top != color {
                            expected_solid = false;
                        }
                        bits &= bits - 1;
                    }
                    assert!(
                        !expected_solid,
                        "{pattern:?}: Vector face-edge seam at texel ({x}, {y}): {vector_color:?}, expected {color:?}"
                    );
                }
            }
            assert!(
                solid > 100,
                "{pattern:?}: too few solid interior texels ({solid})"
            );
        }
    }

    #[test]
    fn solid_pattern_stays_flat_per_face_regions() {
        for mode in [PaintMode::Pixel, PaintMode::Vector] {
            let (mesh, paint) = paint_pattern(
                "mushroom",
                3,
                PolyCount::Low,
                mode,
                128,
                GeneratorPattern::Solid,
            );
            let frame = PatternFrame::new(&mesh, "mushroom", &TEST_COLORS, GeneratorPattern::Solid)
                .expect("frame");
            let composite = paint.composite(Channel::Base);
            assert_eq!(
                faces_with_multiple_palette_colors(&paint, &composite, &frame),
                0,
                "{mode:?}: a solid face has more than one colour"
            );
            for color in [TEST_COLORS[0], TEST_COLORS[1]] {
                let present = paint.coverage().iter().enumerate().any(|(index, covered)| {
                    if *covered == 0 {
                        return false;
                    }
                    let at = index * 4;
                    [composite[at], composite[at + 1], composite[at + 2]] == color
                });
                assert!(
                    present,
                    "{mode:?}: solid mushroom misses recipe colour {color:?}"
                );
            }
            if mode == PaintMode::Pixel {
                assert_eq!(
                    blended_covered_pixels(&paint, &composite),
                    0,
                    "Pixel solid paint should have no blended pixels"
                );
            }
            if mode == PaintMode::Vector {
                let shapes = paint
                    .vector_source()
                    .shapes(Channel::Base, 0)
                    .expect("base shapes");
                assert_eq!(shapes.len(), mesh.triangle_count());
                assert!(
                    shapes
                        .iter()
                        .all(|shape| matches!(&shape.kind, ShapeKind::Polygon { points } if points.len() == 3)),
                    "solid Vector paint keeps one triangle polygon per UV triangle"
                );
            }
        }
    }

    #[test]
    fn generator_paint_rejects_bad_colours_and_patterns() {
        let asset = generate_asset("mushroom", 3, 1.0, PolyCount::Low).expect("mushroom");
        let mut paint = Paint::unwrap_mode(&asset.mesh, 64, PaintMode::Pixel).expect("unwrap");
        let error = paint
            .paint_generator_faces(
                &asset.mesh,
                0,
                "mushroom",
                &TEST_COLORS[..2],
                GeneratorPattern::Solid,
            )
            .expect_err("two colours must fail");
        assert!(error.contains("generator paint needs 3 colours"), "{error}");
        let error = paint
            .paint_generator_faces(
                &asset.mesh,
                0,
                "house",
                &paint_spec("house").default_colors(),
                GeneratorPattern::Spots,
            )
            .expect_err("house does not offer spots");
        assert!(
            error.contains("house paint pattern must be one of"),
            "{error}"
        );
        let error = paint
            .paint_generator_faces(
                &asset.mesh,
                1,
                "mushroom",
                &TEST_COLORS,
                GeneratorPattern::Solid,
            )
            .expect_err("face range outside the UV layout must fail");
        assert!(error.contains("outside the UV layout"), "{error}");
        let error = paint
            .paint_generator_faces(
                &asset.mesh,
                usize::MAX,
                "mushroom",
                &TEST_COLORS,
                GeneratorPattern::Solid,
            )
            .expect_err("face range overflow must fail");
        assert!(error.contains("face range overflow"), "{error}");
        assert_eq!(
            paint.painted_texels(Channel::Base, 0),
            0,
            "failed generator paint must not change pixels"
        );
    }

    #[test]
    fn vector_patterns_fit_all_kinds_within_shape_limits() {
        for &kind in KINDS {
            let spec = paint_spec(kind);
            let asset = generate_asset(kind, 7, 1.0, PolyCount::High).expect("generated asset");
            let paint = Paint::unwrap_mode(&asset.mesh, 256, PaintMode::Vector).expect("unwrap");
            for pattern in spec.patterns {
                let mut patterned = paint.clone();
                patterned
                    .paint_generator_faces(&asset.mesh, 0, kind, &spec.default_colors(), *pattern)
                    .unwrap_or_else(|error| panic!("{kind} {pattern:?}: {error}"));
                patterned.validate(&asset.mesh).expect("valid paint");
                let shapes = patterned.vector_shape_count();
                assert!(
                    shapes <= MAX_SHAPES_PER_LAYER.min(MAX_SHAPES_PER_DOCUMENT),
                    "{kind} {pattern:?}: {shapes} shapes exceed the Vector limit"
                );
            }
        }
    }
}
