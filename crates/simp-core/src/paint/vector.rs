//! Shapes-only Vector paint data: closed filled shapes, linear and radial
//! gradients, strict JSON records and validation.
//!
//! Coordinates are UV units with u right and v down, origin top-left. Shapes
//! are paint order per layer: first is bottom, last is top.

use std::f32::consts::PI;

use serde_json::{Map, Value as Json, json};

use crate::paint::{CHANNEL_COUNT, Channel, LAYER_COUNT};

/// Most shapes one channel layer can hold.
pub const MAX_SHAPES_PER_LAYER: usize = 4096;
/// Most shapes a document can hold across all 18 layers.
pub const MAX_SHAPES_PER_DOCUMENT: usize = 16384;
/// Most gradient stops one fill can hold.
pub const MAX_GRADIENT_STOPS: usize = 8;
/// Most points one polygon can hold.
pub const MAX_POLYGON_POINTS: usize = 64;
/// Smallest accepted geometry size or gradient span.
pub const MIN_SHAPE_SIZE: f32 = 0.0001;
/// 4x4 subsample offsets from a texel centre, in texel units.
pub(crate) const SAMPLE_OFFSETS: [f32; 4] = [-0.375, -0.125, 0.125, 0.375];
const BOUNDS_EPSILON: f32 = 1e-5;

/// Document paint mode. Pixel and Vector are exclusive modes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaintMode {
    #[default]
    Unset,
    Pixel,
    Vector,
}

impl PaintMode {
    /// Mode name used in files and commands.
    pub fn name(self) -> &'static str {
        match self {
            Self::Unset => "unset",
            Self::Pixel => "pixel",
            Self::Vector => "vector",
        }
    }

    /// File mode name, or `None` for Unset (omitted in `doc.json`).
    pub fn file_name(self) -> Option<&'static str> {
        match self {
            Self::Unset => None,
            Self::Pixel => Some("pixel"),
            Self::Vector => Some("vector"),
        }
    }

    /// Parse `pixel` or `vector`.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "pixel" => Some(Self::Pixel),
            "vector" => Some(Self::Vector),
            _ => None,
        }
    }
}

/// One fill value: an sRGB colour byte triplet or a scalar in 0..=1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Color([u8; 3]),
    Scalar(f32),
}

impl Value {
    /// True when this value kind is valid for `channel`.
    pub fn matches_channel(self, channel: Channel) -> bool {
        match self {
            Self::Color(_) => channel.is_color(),
            Self::Scalar(_) => !channel.is_color(),
        }
    }

    /// RGB bytes written to the channel map.
    #[inline]
    pub fn rgb(self) -> [u8; 3] {
        match self {
            Self::Color(rgb) => rgb,
            Self::Scalar(value) => {
                let byte = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
                [byte, byte, byte]
            }
        }
    }

    fn interpolate(a: Self, b: Self, t: f32) -> Self {
        match (a, b) {
            (Self::Color(a), Self::Color(b)) => {
                let mix = |x: u8, y: u8| -> u8 {
                    (x as f32 * (1.0 - t) + y as f32 * t)
                        .round()
                        .clamp(0.0, 255.0) as u8
                };
                Self::Color([mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])])
            }
            (Self::Scalar(a), Self::Scalar(b)) => {
                Self::Scalar((a * (1.0 - t) + b * t).clamp(0.0, 1.0))
            }
            // Validation refuses mixed value kinds for one channel.
            (a, _) => a,
        }
    }
}

/// One gradient stop at `at` in 0..=1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    pub at: f32,
    pub value: Value,
}

/// Shape fill: one solid value, a linear gradient or a radial gradient.
#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Solid(Value),
    Linear {
        from: [f32; 2],
        to: [f32; 2],
        stops: Vec<GradientStop>,
    },
    Radial {
        center: [f32; 2],
        radius: f32,
        stops: Vec<GradientStop>,
    },
}

impl Fill {
    /// Check fill values, geometry and channel value kind.
    pub fn validate(&self, channel: Channel) -> Result<(), String> {
        match self {
            Self::Solid(value) => validate_value(*value, channel, "solid fill"),
            Self::Linear { from, to, stops } => {
                validate_unit_point(*from, "linear fill start")?;
                validate_unit_point(*to, "linear fill end")?;
                let dx = to[0] - from[0];
                let dy = to[1] - from[1];
                if (dx * dx + dy * dy).sqrt() < MIN_SHAPE_SIZE {
                    return Err(format!(
                        "linear fill endpoints must be at least {MIN_SHAPE_SIZE} apart"
                    ));
                }
                validate_stops(stops, channel)
            }
            Self::Radial {
                center,
                radius,
                stops,
            } => {
                validate_unit_point(*center, "radial fill centre")?;
                if !radius.is_finite() || *radius <= MIN_SHAPE_SIZE || *radius > 1.0 {
                    return Err(format!(
                        "radial fill radius must be greater than {MIN_SHAPE_SIZE} and at most 1"
                    ));
                }
                validate_stops(stops, channel)
            }
        }
    }

    /// Value at a UV point. Gradients clamp outside 0..=1.
    #[inline]
    pub fn value_at(&self, uv: [f32; 2]) -> Value {
        match self {
            Self::Solid(value) => *value,
            Self::Linear { from, to, stops } => {
                let dx = to[0] - from[0];
                let dy = to[1] - from[1];
                let len2 = dx * dx + dy * dy;
                let t = if len2 > 0.0 {
                    ((uv[0] - from[0]) * dx + (uv[1] - from[1]) * dy) / len2
                } else {
                    0.0
                };
                gradient_value(stops, t)
            }
            Self::Radial {
                center,
                radius,
                stops,
            } => {
                let dx = uv[0] - center[0];
                let dy = uv[1] - center[1];
                gradient_value(stops, (dx * dx + dy * dy).sqrt() / radius)
            }
        }
    }
}

fn gradient_value(stops: &[GradientStop], t: f32) -> Value {
    let t = t.clamp(0.0, 1.0);
    let Some(first) = stops.first() else {
        return Value::Scalar(0.0);
    };
    if t <= first.at {
        return first.value;
    }
    for pair in stops.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if t <= b.at {
            let span = b.at - a.at;
            let local = if span > 0.0 { (t - a.at) / span } else { 0.0 };
            return Value::interpolate(a.value, b.value, local.clamp(0.0, 1.0));
        }
    }
    stops.last().map_or(first.value, |stop| stop.value)
}

fn validate_stops(stops: &[GradientStop], channel: Channel) -> Result<(), String> {
    if !(2..=MAX_GRADIENT_STOPS).contains(&stops.len()) {
        return Err(format!(
            "gradient needs 2 to {MAX_GRADIENT_STOPS} stops, got {}",
            stops.len()
        ));
    }
    for (index, stop) in stops.iter().enumerate() {
        if !stop.at.is_finite() || !(0.0..=1.0).contains(&stop.at) {
            return Err("gradient stop position must be between 0 and 1".into());
        }
        validate_value(stop.value, channel, "gradient stop")?;
        if index == 0 && stop.at != 0.0 {
            return Err("gradient first stop must be at 0".into());
        }
        if index == stops.len() - 1 && stop.at != 1.0 {
            return Err("gradient last stop must be at 1".into());
        }
        if index > 0 && stop.at <= stops[index - 1].at {
            return Err("gradient stop positions must strictly increase".into());
        }
    }
    Ok(())
}

fn validate_value(value: Value, channel: Channel, what: &str) -> Result<(), String> {
    if !value.matches_channel(channel) {
        let expected = if channel.is_color() { "color" } else { "value" };
        return Err(format!(
            "{what} must use `{expected}` for channel {}",
            channel.name()
        ));
    }
    if let Value::Scalar(number) = value
        && (!number.is_finite() || !(0.0..=1.0).contains(&number))
    {
        return Err(format!("{what} value must be between 0 and 1"));
    }
    Ok(())
}

/// Shape geometry in UV coordinates.
#[derive(Clone, Debug, PartialEq)]
pub enum ShapeKind {
    Circle {
        center: [f32; 2],
        radius: f32,
    },
    Ellipse {
        center: [f32; 2],
        radii: [f32; 2],
        rotation: f32,
    },
    Rect {
        center: [f32; 2],
        half_size: [f32; 2],
        rotation: f32,
    },
    Polygon {
        points: Vec<[f32; 2]>,
    },
}

impl ShapeKind {
    fn name(&self) -> &'static str {
        match self {
            Self::Circle { .. } => "circle",
            Self::Ellipse { .. } => "ellipse",
            Self::Rect { .. } => "rect",
            Self::Polygon { .. } => "polygon",
        }
    }

    /// True when a UV point is inside the shape.
    #[inline]
    pub fn contains(&self, uv: [f32; 2]) -> bool {
        match self {
            Self::Circle { center, radius } => {
                let dx = uv[0] - center[0];
                let dy = uv[1] - center[1];
                dx * dx + dy * dy <= radius * radius
            }
            Self::Ellipse {
                center,
                radii,
                rotation,
            } => {
                let (x, y) = to_local(uv, *center, *rotation);
                let ex = x / radii[0];
                let ey = y / radii[1];
                ex * ex + ey * ey <= 1.0
            }
            Self::Rect {
                center,
                half_size,
                rotation,
            } => {
                let (x, y) = to_local(uv, *center, *rotation);
                x.abs() <= half_size[0] && y.abs() <= half_size[1]
            }
            Self::Polygon { points } => point_in_polygon(uv, points),
        }
    }

    /// UV bounds `[min_u, min_v, max_u, max_v]`.
    pub fn bounds(&self) -> [f32; 4] {
        match self {
            Self::Circle { center, radius } => [
                center[0] - radius,
                center[1] - radius,
                center[0] + radius,
                center[1] + radius,
            ],
            Self::Ellipse {
                center,
                radii,
                rotation,
            } => {
                let (sin, cos) = rotation.sin_cos();
                let extent_u = ((cos * radii[0]).powi(2) + (sin * radii[1]).powi(2)).sqrt();
                let extent_v = ((sin * radii[0]).powi(2) + (cos * radii[1]).powi(2)).sqrt();
                [
                    center[0] - extent_u,
                    center[1] - extent_v,
                    center[0] + extent_u,
                    center[1] + extent_v,
                ]
            }
            Self::Rect {
                center,
                half_size,
                rotation,
            } => {
                let (sin, cos) = rotation.sin_cos();
                let extent_u = cos.abs() * half_size[0] + sin.abs() * half_size[1];
                let extent_v = sin.abs() * half_size[0] + cos.abs() * half_size[1];
                [
                    center[0] - extent_u,
                    center[1] - extent_v,
                    center[0] + extent_u,
                    center[1] + extent_v,
                ]
            }
            Self::Polygon { points } => {
                let mut min_u = f32::INFINITY;
                let mut min_v = f32::INFINITY;
                let mut max_u = f32::NEG_INFINITY;
                let mut max_v = f32::NEG_INFINITY;
                for point in points {
                    min_u = min_u.min(point[0]);
                    min_v = min_v.min(point[1]);
                    max_u = max_u.max(point[0]);
                    max_v = max_v.max(point[1]);
                }
                [min_u, min_v, max_u, max_v]
            }
        }
    }

    fn validate(&self) -> Result<(), String> {
        match self {
            Self::Circle { center, radius } => {
                validate_unit_point(*center, "circle center")?;
                validate_size(*radius, "circle radius")?;
                let bounds = self.bounds();
                validate_bounds(bounds, "circle")
            }
            Self::Ellipse {
                center,
                radii,
                rotation,
            } => {
                validate_unit_point(*center, "ellipse center")?;
                validate_size(radii[0], "ellipse radius u")?;
                validate_size(radii[1], "ellipse radius v")?;
                validate_rotation(*rotation)?;
                validate_bounds(self.bounds(), "ellipse")
            }
            Self::Rect {
                center,
                half_size,
                rotation,
            } => {
                validate_unit_point(*center, "rect center")?;
                validate_size(half_size[0], "rect half size u")?;
                validate_size(half_size[1], "rect half size v")?;
                validate_rotation(*rotation)?;
                validate_bounds(self.bounds(), "rect")
            }
            Self::Polygon { points } => {
                if !(3..=MAX_POLYGON_POINTS).contains(&points.len()) {
                    return Err(format!(
                        "polygon needs 3 to {MAX_POLYGON_POINTS} points, got {}",
                        points.len()
                    ));
                }
                for (index, point) in points.iter().enumerate() {
                    validate_unit_point(*point, &format!("polygon point {index}"))?;
                }
                let mut area = 0.0f32;
                for index in 0..points.len() {
                    let a = points[index];
                    let b = points[(index + 1) % points.len()];
                    if a == b {
                        return Err("polygon has a repeated point".into());
                    }
                    area += a[0] * b[1] - b[0] * a[1];
                }
                if area.abs() * 0.5 <= 1e-9 {
                    return Err("polygon has zero area".into());
                }
                let count = points.len();
                for i in 0..count {
                    for j in (i + 1)..count {
                        let adjacent = j == i + 1 || (i == 0 && j == count - 1);
                        if adjacent {
                            continue;
                        }
                        if segments_intersect(
                            points[i],
                            points[(i + 1) % count],
                            points[j],
                            points[(j + 1) % count],
                        ) {
                            return Err(
                                "polygon must be a simple contour with no self-intersection".into(),
                            );
                        }
                    }
                }
                Ok(())
            }
        }
    }
}

#[inline]
fn to_local(uv: [f32; 2], center: [f32; 2], rotation: f32) -> (f32, f32) {
    let (sin, cos) = rotation.sin_cos();
    let dx = uv[0] - center[0];
    let dy = uv[1] - center[1];
    (cos * dx + sin * dy, -sin * dx + cos * dy)
}

#[inline]
fn point_in_polygon(uv: [f32; 2], points: &[[f32; 2]]) -> bool {
    let mut winding = 0i32;
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        let cross = (b[0] - a[0]) * (uv[1] - a[1]) - (uv[0] - a[0]) * (b[1] - a[1]);
        if a[1] <= uv[1] {
            if b[1] > uv[1] && cross > 0.0 {
                winding += 1;
            }
        } else if b[1] <= uv[1] && cross < 0.0 {
            winding -= 1;
        }
    }
    winding != 0
}

fn segments_intersect(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> bool {
    let orient = |p: [f32; 2], q: [f32; 2], r: [f32; 2]| -> f32 {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let on_segment = |p: [f32; 2], q: [f32; 2], r: [f32; 2]| -> bool {
        q[0] >= p[0].min(r[0]) - 1e-6
            && q[0] <= p[0].max(r[0]) + 1e-6
            && q[1] >= p[1].min(r[1]) - 1e-6
            && q[1] <= p[1].max(r[1]) + 1e-6
    };
    let o1 = orient(a, b, c);
    let o2 = orient(a, b, d);
    let o3 = orient(c, d, a);
    let o4 = orient(c, d, b);
    let eps = 1e-7;
    if ((o1 > eps && o2 < -eps) || (o1 < -eps && o2 > eps))
        && ((o3 > eps && o4 < -eps) || (o3 < -eps && o4 > eps))
    {
        return true;
    }
    (o1.abs() <= eps && on_segment(a, c, b))
        || (o2.abs() <= eps && on_segment(a, d, b))
        || (o3.abs() <= eps && on_segment(c, a, d))
        || (o4.abs() <= eps && on_segment(c, b, d))
}

fn validate_unit_point(point: [f32; 2], what: &str) -> Result<(), String> {
    if !point[0].is_finite() || !point[1].is_finite() {
        return Err(format!("{what} is not finite"));
    }
    if !(0.0..=1.0).contains(&point[0]) || !(0.0..=1.0).contains(&point[1]) {
        return Err(format!("{what} must stay in 0..=1"));
    }
    Ok(())
}

fn validate_size(value: f32, what: &str) -> Result<(), String> {
    if !value.is_finite() || value <= MIN_SHAPE_SIZE {
        return Err(format!("{what} must be greater than {MIN_SHAPE_SIZE}"));
    }
    Ok(())
}

fn validate_rotation(rotation: f32) -> Result<(), String> {
    if !rotation.is_finite() || !(-PI..=PI).contains(&rotation) {
        return Err("rotation must be between -pi and pi radians".into());
    }
    Ok(())
}

fn validate_bounds(bounds: [f32; 4], what: &str) -> Result<(), String> {
    if bounds[0] < -BOUNDS_EPSILON
        || bounds[1] < -BOUNDS_EPSILON
        || bounds[2] > 1.0 + BOUNDS_EPSILON
        || bounds[3] > 1.0 + BOUNDS_EPSILON
    {
        return Err(format!("{what} bounds must stay in 0..=1"));
    }
    Ok(())
}

/// One stored vector shape.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub id: u32,
    pub kind: ShapeKind,
    pub fill: Fill,
    pub opacity: f32,
}

/// A shape record without its id, as used by shape commands.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeInput {
    pub kind: ShapeKind,
    pub fill: Fill,
    pub opacity: f32,
}

impl ShapeInput {
    /// Parse a section 2.4 shape object without `id`.
    pub fn from_json(value: &Json, channel: Channel) -> Result<Self, String> {
        parse_shape(value, channel, false).map(|(_, input)| input)
    }

    /// Shape JSON record without `id`.
    pub fn to_json(&self) -> Json {
        Json::Object(shape_fields(&self.kind, &self.fill, self.opacity))
    }

    /// Check geometry, fill and opacity for `channel`.
    pub fn validate(&self, channel: Channel) -> Result<(), String> {
        validate_shape_parts(&self.kind, &self.fill, self.opacity, channel)
    }
}

fn hash_point(feed: &mut impl FnMut(u32), point: [f32; 2]) {
    feed(point[0].to_bits());
    feed(point[1].to_bits());
}

fn hash_value(feed: &mut impl FnMut(u32), value: Value) {
    match value {
        Value::Color(rgb) => {
            feed(1);
            for byte in rgb {
                feed(u32::from(byte));
            }
        }
        Value::Scalar(scalar) => {
            feed(2);
            feed(scalar.to_bits());
        }
    }
}

fn hash_stops(feed: &mut impl FnMut(u32), stops: &[GradientStop]) {
    feed(stops.len() as u32);
    for stop in stops {
        feed(stop.at.to_bits());
        hash_value(feed, stop.value);
    }
}

fn hash_shape_kind(kind: &ShapeKind, feed: &mut impl FnMut(u32)) {
    match kind {
        ShapeKind::Circle { center, radius } => {
            feed(1);
            hash_point(feed, *center);
            feed(radius.to_bits());
        }
        ShapeKind::Ellipse {
            center,
            radii,
            rotation,
        } => {
            feed(2);
            hash_point(feed, *center);
            feed(radii[0].to_bits());
            feed(radii[1].to_bits());
            feed(rotation.to_bits());
        }
        ShapeKind::Rect {
            center,
            half_size,
            rotation,
        } => {
            feed(3);
            hash_point(feed, *center);
            feed(half_size[0].to_bits());
            feed(half_size[1].to_bits());
            feed(rotation.to_bits());
        }
        ShapeKind::Polygon { points } => {
            feed(4);
            feed(points.len() as u32);
            for point in points {
                hash_point(feed, *point);
            }
        }
    }
}

fn hash_fill(fill: &Fill, feed: &mut impl FnMut(u32)) {
    match fill {
        Fill::Solid(value) => {
            feed(11);
            hash_value(feed, *value);
        }
        Fill::Linear { from, to, stops } => {
            feed(12);
            hash_point(feed, *from);
            hash_point(feed, *to);
            hash_stops(feed, stops);
        }
        Fill::Radial {
            center,
            radius,
            stops,
        } => {
            feed(13);
            hash_point(feed, *center);
            feed(radius.to_bits());
            hash_stops(feed, stops);
        }
    }
}

fn shape_fields(kind: &ShapeKind, fill: &Fill, opacity: f32) -> Map<String, Json> {
    let mut out = Map::new();
    out.insert("kind".into(), json!(kind.name()));
    match kind {
        ShapeKind::Circle { center, radius } => {
            out.insert("center".into(), json!(center));
            out.insert("radius".into(), json!(radius));
        }
        ShapeKind::Ellipse {
            center,
            radii,
            rotation,
        } => {
            out.insert("center".into(), json!(center));
            out.insert("radii".into(), json!(radii));
            out.insert("rotation".into(), json!(rotation));
        }
        ShapeKind::Rect {
            center,
            half_size,
            rotation,
        } => {
            out.insert("center".into(), json!(center));
            out.insert("half_size".into(), json!(half_size));
            out.insert("rotation".into(), json!(rotation));
        }
        ShapeKind::Polygon { points } => {
            out.insert("points".into(), json!(points));
        }
    }
    out.insert("fill".into(), fill.to_json());
    out.insert("opacity".into(), json!(opacity));
    out
}

fn validate_shape_parts(
    kind: &ShapeKind,
    fill: &Fill,
    opacity: f32,
    channel: Channel,
) -> Result<(), String> {
    kind.validate()?;
    fill.validate(channel)?;
    if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
        return Err("shape opacity must be between 0 and 1".into());
    }
    Ok(())
}

impl Shape {
    /// Check geometry, fill and opacity for `channel`.
    pub fn validate(&self, channel: Channel) -> Result<(), String> {
        validate_shape_parts(&self.kind, &self.fill, self.opacity, channel)
    }

    /// Parse a stored shape record for `channel`, including `id`.
    pub fn from_json(value: &Json, channel: Channel) -> Result<Self, String> {
        let (id, input) = parse_shape(value, channel, true)?;
        Ok(Self {
            id: id.unwrap_or(0),
            kind: input.kind,
            fill: input.fill,
            opacity: input.opacity,
        })
    }

    /// Shape data without its id, for edits that keep the existing id.
    pub fn input(&self) -> ShapeInput {
        ShapeInput {
            kind: self.kind.clone(),
            fill: self.fill.clone(),
            opacity: self.opacity,
        }
    }

    /// Stored shape JSON record.
    pub fn to_json(&self) -> Json {
        let mut out = shape_fields(&self.kind, &self.fill, self.opacity);
        out.insert("id".into(), json!(self.id));
        Json::Object(out)
    }

    /// Bit mask of the fixed 4x4 sample grid inside the shape for one pixel.
    /// `center` is the pixel centre in UV units; bit `sy * 4 + sx` is sample
    /// `(sx, sy)`. Each shape kind tests its samples with the same math as
    /// [`ShapeKind::contains`], with rotation and row terms hoisted out of the
    /// 4x4 loop and a row scan for polygons.
    #[inline]
    pub(crate) fn sample_mask_at(&self, center: [f32; 2], resolution: u32) -> u16 {
        let step = 1.0 / resolution.max(1) as f32;
        let mut mask = 0u16;
        match &self.kind {
            ShapeKind::Circle { center: c, radius } => {
                let r2 = radius * radius;
                for (sy, &offset_y) in SAMPLE_OFFSETS.iter().enumerate() {
                    let dy = center[1] + offset_y * step - c[1];
                    let dy2 = dy * dy;
                    for (sx, &offset_x) in SAMPLE_OFFSETS.iter().enumerate() {
                        let dx = center[0] + offset_x * step - c[0];
                        if dx * dx + dy2 <= r2 {
                            mask |= 1 << (sy * 4 + sx);
                        }
                    }
                }
            }
            ShapeKind::Ellipse {
                center: c,
                radii,
                rotation,
            } => {
                let (sin, cos) = rotation.sin_cos();
                for (sy, &offset_y) in SAMPLE_OFFSETS.iter().enumerate() {
                    let y = center[1] + offset_y * step;
                    for (sx, &offset_x) in SAMPLE_OFFSETS.iter().enumerate() {
                        let x = center[0] + offset_x * step;
                        let dx = x - c[0];
                        let dy = y - c[1];
                        let lx = (cos * dx + sin * dy) / radii[0];
                        let ly = (-sin * dx + cos * dy) / radii[1];
                        if lx * lx + ly * ly <= 1.0 {
                            mask |= 1 << (sy * 4 + sx);
                        }
                    }
                }
            }
            ShapeKind::Rect {
                center: c,
                half_size,
                rotation,
            } => {
                let (sin, cos) = rotation.sin_cos();
                for (sy, &offset_y) in SAMPLE_OFFSETS.iter().enumerate() {
                    let y = center[1] + offset_y * step;
                    for (sx, &offset_x) in SAMPLE_OFFSETS.iter().enumerate() {
                        let x = center[0] + offset_x * step;
                        let dx = x - c[0];
                        let dy = y - c[1];
                        let lx = cos * dx + sin * dy;
                        let ly = -sin * dx + cos * dy;
                        if lx.abs() <= half_size[0] && ly.abs() <= half_size[1] {
                            mask |= 1 << (sy * 4 + sx);
                        }
                    }
                }
            }
            ShapeKind::Polygon { points } => {
                let count = points.len();
                for (sy, &offset_y) in SAMPLE_OFFSETS.iter().enumerate() {
                    let y = center[1] + offset_y * step;
                    let mut winding = [0i32; 4];
                    for index in 0..count {
                        let a = points[index];
                        let b = points[(index + 1) % count];
                        let up = a[1] <= y && y < b[1];
                        let down = b[1] <= y && y < a[1];
                        if !up && !down {
                            continue;
                        }
                        let ex = b[0] - a[0];
                        let ey = b[1] - a[1];
                        for (sx, &offset_x) in SAMPLE_OFFSETS.iter().enumerate() {
                            let x = center[0] + offset_x * step;
                            let cross = ex * (y - a[1]) - (x - a[0]) * ey;
                            if up {
                                if cross > 0.0 {
                                    winding[sx] += 1;
                                }
                            } else if cross < 0.0 {
                                winding[sx] -= 1;
                            }
                        }
                    }
                    for (sx, &value) in winding.iter().enumerate() {
                        if value != 0 {
                            mask |= 1 << (sy * 4 + sx);
                        }
                    }
                }
            }
        }
        mask
    }

    /// Fraction of a fixed 4x4 sample grid inside the shape for one pixel.
    /// `center` is the pixel centre in UV units.
    pub fn coverage_at(&self, center: [f32; 2], resolution: u32) -> f32 {
        self.sample_mask_at(center, resolution).count_ones() as f32 / 16.0
    }

    /// True when the shape bounding box touches the pixel around `center`.
    #[inline]
    pub fn touches_pixel(&self, center: [f32; 2], resolution: u32) -> bool {
        let bounds = self.kind.bounds();
        let half = 0.5 / resolution.max(1) as f32;
        center[0] + half >= bounds[0]
            && center[0] - half <= bounds[2]
            && center[1] + half >= bounds[1]
            && center[1] - half <= bounds[3]
    }

    /// Fill RGB bytes at the pixel centre.
    #[inline]
    pub fn fill_rgb(&self, uv: [f32; 2]) -> [u8; 3] {
        self.fill.value_at(uv).rgb()
    }
}

impl Fill {
    /// JSON fill record. `channel` chooses the value key.
    pub fn to_json(&self) -> Json {
        match self {
            Self::Solid(value) => {
                let mut out = Map::new();
                out.insert("type".into(), json!("solid"));
                insert_value(&mut out, *value);
                Json::Object(out)
            }
            Self::Linear { from, to, stops } => {
                let mut out = Map::new();
                out.insert("type".into(), json!("linear"));
                out.insert("from".into(), json!(from));
                out.insert("to".into(), json!(to));
                out.insert("stops".into(), stops_json(stops));
                Json::Object(out)
            }
            Self::Radial {
                center,
                radius,
                stops,
            } => {
                let mut out = Map::new();
                out.insert("type".into(), json!("radial"));
                out.insert("center".into(), json!(center));
                out.insert("radius".into(), json!(radius));
                out.insert("stops".into(), stops_json(stops));
                Json::Object(out)
            }
        }
    }
}

fn insert_value(out: &mut Map<String, Json>, value: Value) {
    match value {
        Value::Color(rgb) => {
            out.insert("color".into(), json!(color_text(rgb)));
        }
        Value::Scalar(number) => {
            out.insert("value".into(), json!(number));
        }
    }
}

fn stops_json(stops: &[GradientStop]) -> Json {
    Json::Array(
        stops
            .iter()
            .map(|stop| {
                let mut out = Map::new();
                out.insert("at".into(), json!(stop.at));
                insert_value(&mut out, stop.value);
                Json::Object(out)
            })
            .collect(),
    )
}

/// Lower-case `#rrggbb` colour text.
pub fn color_text(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

fn parse_shape(
    value: &Json,
    channel: Channel,
    with_id: bool,
) -> Result<(Option<u32>, ShapeInput), String> {
    let Some(object) = value.as_object() else {
        return Err("shape must be a JSON object".into());
    };
    let kind = object
        .get("kind")
        .and_then(Json::as_str)
        .ok_or_else(|| "shape needs a `kind` string".to_string())?;
    let id = if with_id {
        Some(parse_u32(object.get("id"), "shape id")?)
    } else {
        None
    };
    let mut allowed: Vec<&str> = vec!["kind", "fill", "opacity"];
    if with_id {
        allowed.push("id");
    }
    let kind_value = match kind {
        "circle" => {
            allowed.extend_from_slice(&["center", "radius"]);
            let center = parse_point(required(object, "center")?, "circle center")?;
            let radius = parse_number(required(object, "radius")?, "circle radius")?;
            ShapeKind::Circle { center, radius }
        }
        "ellipse" => {
            allowed.extend_from_slice(&["center", "radii", "rotation"]);
            let center = parse_point(required(object, "center")?, "ellipse center")?;
            let radii = parse_point(required(object, "radii")?, "ellipse radii")?;
            let rotation = parse_number(required(object, "rotation")?, "ellipse rotation")?;
            ShapeKind::Ellipse {
                center,
                radii,
                rotation,
            }
        }
        "rect" => {
            allowed.extend_from_slice(&["center", "half_size", "rotation"]);
            let center = parse_point(required(object, "center")?, "rect center")?;
            let half_size = parse_point(required(object, "half_size")?, "rect half size")?;
            let rotation = parse_number(required(object, "rotation")?, "rect rotation")?;
            ShapeKind::Rect {
                center,
                half_size,
                rotation,
            }
        }
        "polygon" => {
            allowed.push("points");
            let points_value = required(object, "points")?;
            let Some(points_array) = points_value.as_array() else {
                return Err("polygon points must be an array".into());
            };
            if !(3..=MAX_POLYGON_POINTS).contains(&points_array.len()) {
                return Err(format!(
                    "polygon needs 3 to {MAX_POLYGON_POINTS} points, got {}",
                    points_array.len()
                ));
            }
            let mut points = Vec::with_capacity(points_array.len());
            for point in points_array {
                points.push(parse_point(point, "polygon point")?);
            }
            ShapeKind::Polygon { points }
        }
        other => return Err(format!("unknown shape kind: {other}")),
    };
    if let Some(key) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(format!("unknown shape field: {key}"));
    }
    let fill = Fill::from_json(required(object, "fill")?, channel)?;
    let opacity = match object.get("opacity") {
        Some(value) => parse_number(value, "shape opacity")?,
        None => 1.0,
    };
    let input = ShapeInput {
        kind: kind_value,
        fill,
        opacity,
    };
    input.validate(channel)?;
    Ok((id, input))
}

fn required<'a>(object: &'a Map<String, Json>, key: &str) -> Result<&'a Json, String> {
    object
        .get(key)
        .ok_or_else(|| format!("shape is missing `{key}`"))
}

impl Fill {
    /// Strictly parse a fill record for `channel`.
    pub fn from_json(value: &Json, channel: Channel) -> Result<Self, String> {
        let Some(object) = value.as_object() else {
            return Err("fill must be a JSON object".into());
        };
        let kind = object
            .get("type")
            .and_then(Json::as_str)
            .ok_or_else(|| "fill needs a `type` string".to_string())?;
        match kind {
            "solid" => {
                check_keys(object, &["type", "color", "value"], "solid fill")?;
                Ok(Self::Solid(parse_fill_value(object, channel)?))
            }
            "linear" => {
                check_keys(object, &["type", "from", "to", "stops"], "linear fill")?;
                let from = parse_point(
                    object
                        .get("from")
                        .ok_or_else(|| "linear fill is missing `from`".to_string())?,
                    "linear fill start",
                )?;
                let to = parse_point(
                    object
                        .get("to")
                        .ok_or_else(|| "linear fill is missing `to`".to_string())?,
                    "linear fill end",
                )?;
                let stops = parse_stops(object.get("stops"), channel)?;
                Ok(Self::Linear { from, to, stops })
            }
            "radial" => {
                check_keys(
                    object,
                    &["type", "center", "radius", "stops"],
                    "radial fill",
                )?;
                let center = parse_point(
                    object
                        .get("center")
                        .ok_or_else(|| "radial fill is missing `center`".to_string())?,
                    "radial fill centre",
                )?;
                let radius = parse_number(
                    object
                        .get("radius")
                        .ok_or_else(|| "radial fill is missing `radius`".to_string())?,
                    "radial fill radius",
                )?;
                let stops = parse_stops(object.get("stops"), channel)?;
                Ok(Self::Radial {
                    center,
                    radius,
                    stops,
                })
            }
            other => Err(format!("unknown fill type: {other}")),
        }
    }
}

fn check_keys(object: &Map<String, Json>, allowed: &[&str], what: &str) -> Result<(), String> {
    if let Some(key) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(format!("unknown {what} field: {key}"));
    }
    Ok(())
}

fn parse_fill_value(object: &Map<String, Json>, channel: Channel) -> Result<Value, String> {
    let key = if channel.is_color() { "color" } else { "value" };
    let other = if channel.is_color() { "value" } else { "color" };
    if object.contains_key(other) {
        return Err(format!(
            "fill must use `{key}`, not `{other}`, for channel {}",
            channel.name()
        ));
    }
    let Some(value) = object.get(key) else {
        return Err(format!("fill is missing `{key}`"));
    };
    parse_value(value, channel)
}

fn parse_value(value: &Json, channel: Channel) -> Result<Value, String> {
    if channel.is_color() {
        let Some(text) = value.as_str() else {
            return Err("fill color must be a #rrggbb string".into());
        };
        let hex = text
            .strip_prefix('#')
            .ok_or_else(|| "fill color must be a #rrggbb string".to_string())?;
        if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("fill color must be a #rrggbb string".into());
        }
        let component = |range: std::ops::Range<usize>| -> Result<u8, String> {
            u8::from_str_radix(&hex[range], 16)
                .map_err(|_| "fill color must be a #rrggbb string".to_string())
        };
        Ok(Value::Color([
            component(0..2)?,
            component(2..4)?,
            component(4..6)?,
        ]))
    } else {
        if value.is_string() {
            return Err(format!(
                "fill must use `value`, not `color`, for channel {}",
                channel.name()
            ));
        }
        Ok(Value::Scalar(parse_number(value, "fill value")?))
    }
}

fn parse_stops(value: Option<&Json>, channel: Channel) -> Result<Vec<GradientStop>, String> {
    let Some(stops_value) = value else {
        return Err("gradient is missing `stops`".into());
    };
    let Some(array) = stops_value.as_array() else {
        return Err("gradient stops must be an array".into());
    };
    if !(2..=MAX_GRADIENT_STOPS).contains(&array.len()) {
        return Err(format!(
            "gradient needs 2 to {MAX_GRADIENT_STOPS} stops, got {}",
            array.len()
        ));
    }
    let mut stops = Vec::with_capacity(array.len());
    for stop in array {
        let Some(object) = stop.as_object() else {
            return Err("gradient stop must be a JSON object".into());
        };
        check_keys(object, &["at", "color", "value"], "gradient stop")?;
        let at = parse_number(
            object
                .get("at")
                .ok_or_else(|| "gradient stop is missing `at`".to_string())?,
            "gradient stop position",
        )?;
        let key = if channel.is_color() { "color" } else { "value" };
        let other = if channel.is_color() { "value" } else { "color" };
        if object.contains_key(other) {
            return Err(format!(
                "gradient stop must use `{key}`, not `{other}`, for channel {}",
                channel.name()
            ));
        }
        let raw = object
            .get(key)
            .ok_or_else(|| format!("gradient stop is missing `{key}`"))?;
        let value = parse_value(raw, channel)?;
        stops.push(GradientStop { at, value });
    }
    Ok(stops)
}

fn parse_point(value: &Json, what: &str) -> Result<[f32; 2], String> {
    let Some(array) = value.as_array() else {
        return Err(format!("{what} must be a [x, y] pair"));
    };
    if array.len() != 2 {
        return Err(format!("{what} must be a [x, y] pair"));
    }
    Ok([
        parse_number(&array[0], what)?,
        parse_number(&array[1], what)?,
    ])
}

fn parse_number(value: &Json, what: &str) -> Result<f32, String> {
    let Some(number) = value.as_f64() else {
        return Err(format!("{what} must be a number"));
    };
    let number = number as f32;
    if !number.is_finite() {
        return Err(format!("{what} is not finite"));
    }
    Ok(number)
}

fn parse_u32(value: Option<&Json>, what: &str) -> Result<u32, String> {
    let Some(value) = value else {
        return Err(format!("{what} is missing"));
    };
    let Some(number) = value.as_u64() else {
        return Err(format!("{what} must be a non-negative integer"));
    };
    u32::try_from(number).map_err(|_| format!("{what} is too large"))
}

/// One channel layer of vector shapes.
#[derive(Clone, Debug, PartialEq)]
pub struct VectorLayer {
    pub channel: Channel,
    pub layer: usize,
    pub shapes: Vec<Shape>,
}

/// All shapes of a Vector document in paint order.
#[derive(Clone, Debug, PartialEq)]
pub struct VectorPaint {
    next_shape_id: u32,
    layers: Vec<VectorLayer>,
}

impl Default for VectorPaint {
    fn default() -> Self {
        Self::new()
    }
}

impl VectorPaint {
    /// Fresh empty shapes for all 6 channels × 3 layers.
    pub fn new() -> Self {
        let layers = Channel::ALL
            .iter()
            .flat_map(|channel| {
                (0..LAYER_COUNT).map(move |layer| VectorLayer {
                    channel: *channel,
                    layer,
                    shapes: Vec::new(),
                })
            })
            .collect();
        Self {
            next_shape_id: 1,
            layers,
        }
    }

    /// Next id assigned by the next add.
    pub fn next_shape_id(&self) -> u32 {
        self.next_shape_id
    }

    /// All 18 layer records in fixed channel/layer order.
    pub fn layers(&self) -> &[VectorLayer] {
        &self.layers
    }

    /// Shapes in one layer.
    pub fn shapes(&self, channel: Channel, layer: usize) -> Option<&[Shape]> {
        self.layer(channel, layer)
            .map(|record| record.shapes.as_slice())
    }

    /// Layer record for one channel and layer index.
    pub fn layer(&self, channel: Channel, layer: usize) -> Option<&VectorLayer> {
        if layer >= LAYER_COUNT {
            return None;
        }
        self.layers.get(channel.index() * LAYER_COUNT + layer)
    }

    fn layer_mut(&mut self, channel: Channel, layer: usize) -> Option<&mut VectorLayer> {
        if layer >= LAYER_COUNT {
            return None;
        }
        self.layers.get_mut(channel.index() * LAYER_COUNT + layer)
    }

    /// True when no layer has a shape.
    pub fn is_empty(&self) -> bool {
        self.layers.iter().all(|layer| layer.shapes.is_empty())
    }

    /// Total stored shapes across all layers.
    pub fn shape_count(&self) -> usize {
        self.layers.iter().map(|layer| layer.shapes.len()).sum()
    }

    /// Shapes stored in one channel across its three layers.
    pub fn channel_shape_count(&self, channel: Channel) -> usize {
        (0..LAYER_COUNT)
            .filter_map(|layer| self.layer(channel, layer))
            .map(|record| record.shapes.len())
            .sum()
    }

    /// Find a shape by id and return its channel, layer and layer index.
    pub fn locate(&self, id: u32) -> Option<(Channel, usize, usize)> {
        for record in &self.layers {
            if let Some(index) = record.shapes.iter().position(|shape| shape.id == id) {
                return Some((record.channel, record.layer, index));
            }
        }
        None
    }

    /// Append shapes to one layer, assigning consecutive ids.
    pub fn add_shapes(
        &mut self,
        channel: Channel,
        layer: usize,
        inputs: &[ShapeInput],
    ) -> Result<Vec<u32>, String> {
        if layer >= LAYER_COUNT {
            return Err(format!("layer must be between 0 and {}", LAYER_COUNT - 1));
        }
        if inputs.is_empty() {
            return Err("shapes must list at least one shape".into());
        }
        for (index, input) in inputs.iter().enumerate() {
            input
                .validate(channel)
                .map_err(|error| format!("shape {}: {error}", index + 1))?;
        }
        let existing_layer = self
            .layer(channel, layer)
            .map_or(0, |record| record.shapes.len());
        if existing_layer + inputs.len() > MAX_SHAPES_PER_LAYER {
            return Err(format!(
                "layer {} of channel {} can hold at most {MAX_SHAPES_PER_LAYER} shapes",
                layer,
                channel.name()
            ));
        }
        let total = self.shape_count();
        if total + inputs.len() > MAX_SHAPES_PER_DOCUMENT {
            return Err(format!(
                "a document can hold at most {MAX_SHAPES_PER_DOCUMENT} shapes"
            ));
        }
        let start = self.next_shape_id;
        let count = inputs.len() as u32;
        let next = start
            .checked_add(count)
            .ok_or_else(|| "shape ids would pass u32::MAX".to_string())?;
        let added: Vec<u32> = (start..next).collect();
        let record = self
            .layer_mut(channel, layer)
            .ok_or_else(|| format!("layer must be between 0 and {}", LAYER_COUNT - 1))?;
        for (id, input) in added.iter().zip(inputs) {
            record.shapes.push(Shape {
                id: *id,
                kind: input.kind.clone(),
                fill: input.fill.clone(),
                opacity: input.opacity,
            });
        }
        self.next_shape_id = next;
        Ok(added)
    }

    /// Replace one shape's geometry, fill and opacity, keeping its id and
    /// paint order.
    pub fn update_shape(&mut self, id: u32, input: &ShapeInput) -> Result<(), String> {
        let (channel, layer, index) = self
            .locate(id)
            .ok_or_else(|| format!("unknown shape id: {id}"))?;
        input
            .validate(channel)
            .map_err(|error| format!("shape {id}: {error}"))?;
        let record = self
            .layer_mut(channel, layer)
            .ok_or_else(|| format!("unknown shape id: {id}"))?;
        let shape = &mut record.shapes[index];
        shape.kind = input.kind.clone();
        shape.fill = input.fill.clone();
        shape.opacity = input.opacity;
        Ok(())
    }

    /// Delete one shape. Ids are not reused.
    pub fn remove_shape(&mut self, id: u32) -> Result<(), String> {
        let (channel, layer, index) = self
            .locate(id)
            .ok_or_else(|| format!("unknown shape id: {id}"))?;
        let record = self
            .layer_mut(channel, layer)
            .ok_or_else(|| format!("unknown shape id: {id}"))?;
        record.shapes.remove(index);
        Ok(())
    }

    /// Topmost shape in one layer whose geometry contains `uv`.
    pub fn pick(&self, channel: Channel, layer: usize, uv: [f32; 2]) -> Option<u32> {
        if !uv[0].is_finite()
            || !uv[1].is_finite()
            || !(0.0..=1.0).contains(&uv[0])
            || !(0.0..=1.0).contains(&uv[1])
        {
            return None;
        }
        let record = self.layer(channel, layer)?;
        record
            .shapes
            .iter()
            .rev()
            .find(|shape| shape.kind.contains(uv))
            .map(|shape| shape.id)
    }

    /// Clear all shapes in one layer. Returns true when it had shapes.
    pub fn clear_layer(&mut self, channel: Channel, layer: usize) -> Result<bool, String> {
        let Some(record) = self.layer_mut(channel, layer) else {
            return Err(format!("layer must be between 0 and {}", LAYER_COUNT - 1));
        };
        let had = !record.shapes.is_empty();
        record.shapes.clear();
        Ok(had)
    }

    /// Clear every shape in every layer. Returns true when any shape existed.
    pub fn clear_all(&mut self) -> bool {
        let mut had = false;
        for record in &mut self.layers {
            if !record.shapes.is_empty() {
                had = true;
                record.shapes.clear();
            }
        }
        had
    }

    /// Validate layers, ids, limits, geometry, fills and channel value kinds.
    pub fn validate(&self) -> Result<(), String> {
        if self.layers.len() != CHANNEL_COUNT * LAYER_COUNT {
            return Err(format!(
                "vector paint needs {} layers, got {}",
                CHANNEL_COUNT * LAYER_COUNT,
                self.layers.len()
            ));
        }
        if self.next_shape_id == 0 {
            return Err("vector next_shape_id must be at least 1".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut total = 0usize;
        for (index, record) in self.layers.iter().enumerate() {
            let expected_channel = Channel::ALL[index / LAYER_COUNT];
            let expected_layer = index % LAYER_COUNT;
            if record.channel != expected_channel || record.layer != expected_layer {
                return Err(format!(
                    "vector layer {index} must be {} layer {expected_layer}",
                    expected_channel.name()
                ));
            }
            if record.shapes.len() > MAX_SHAPES_PER_LAYER {
                return Err(format!(
                    "layer {} of channel {} holds more than {MAX_SHAPES_PER_LAYER} shapes",
                    record.layer,
                    record.channel.name()
                ));
            }
            total += record.shapes.len();
            for shape in &record.shapes {
                if shape.id == 0 {
                    return Err("shape id must be at least 1".into());
                }
                if !seen.insert(shape.id) {
                    return Err(format!("duplicate shape id: {}", shape.id));
                }
                if shape.id >= self.next_shape_id {
                    return Err(format!(
                        "shape id {} must be less than next_shape_id {}",
                        shape.id, self.next_shape_id
                    ));
                }
                shape
                    .validate(record.channel)
                    .map_err(|error| format!("shape {}: {error}", shape.id))?;
            }
        }
        if total > MAX_SHAPES_PER_DOCUMENT {
            return Err(format!(
                "a document can hold at most {MAX_SHAPES_PER_DOCUMENT} shapes"
            ));
        }
        Ok(())
    }

    /// Stable fingerprint of layer order, shape ids, geometry, fills and
    /// opacity for GUI preview caches. It is not a file format hash.
    pub fn fingerprint(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mut feed = |value: u32| {
            hash ^= u64::from(value);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        };
        feed(self.next_shape_id);
        for layer in &self.layers {
            feed(layer.channel.index() as u32);
            feed(layer.layer as u32);
            for shape in &layer.shapes {
                feed(shape.id);
                feed(shape.opacity.to_bits());
                hash_shape_kind(&shape.kind, &mut feed);
                hash_fill(&shape.fill, &mut feed);
            }
        }
        hash
    }

    /// Canonical `.simp` source `vector.json` record.
    pub fn to_json(&self) -> Json {
        let layers = self
            .layers
            .iter()
            .map(|record| {
                json!({
                    "channel": record.channel.name(),
                    "layer": record.layer,
                    "shapes": record.shapes.iter().map(Shape::to_json).collect::<Vec<_>>(),
                })
            })
            .collect::<Vec<_>>();
        json!({
            "version": 1,
            "next_shape_id": self.next_shape_id,
            "layers": layers,
        })
    }

    /// Strictly parse the canonical `.simp` source `vector.json` record.
    pub fn from_json(value: &Json) -> Result<Self, String> {
        let Some(object) = value.as_object() else {
            return Err("vector.json must be a JSON object".into());
        };
        check_keys(
            object,
            &["version", "next_shape_id", "layers"],
            "vector.json",
        )?;
        let version = match object.get("version") {
            Some(value) => value
                .as_u64()
                .ok_or_else(|| "vector.json version must be an integer".to_string())?,
            None => return Err("vector.json needs `version`".into()),
        };
        if version != 1 {
            return Err(format!("unsupported vector.json version: {version}"));
        }
        let next_shape_id = parse_u32(object.get("next_shape_id"), "vector.json next_shape_id")?;
        if next_shape_id == 0 {
            return Err("vector.json next_shape_id must be at least 1".into());
        }
        let Some(layer_values) = object.get("layers").and_then(Json::as_array) else {
            return Err("vector.json needs a `layers` array".into());
        };
        if layer_values.len() != CHANNEL_COUNT * LAYER_COUNT {
            return Err(format!(
                "vector.json needs {} layer records, got {}",
                CHANNEL_COUNT * LAYER_COUNT,
                layer_values.len()
            ));
        }
        let mut layers = Vec::with_capacity(layer_values.len());
        for (index, layer_value) in layer_values.iter().enumerate() {
            let Some(record) = layer_value.as_object() else {
                return Err(format!("vector layer {index} must be a JSON object"));
            };
            check_keys(record, &["channel", "layer", "shapes"], "vector layer")?;
            let expected_channel = Channel::ALL[index / LAYER_COUNT];
            let expected_layer = index % LAYER_COUNT;
            let channel_name = record
                .get("channel")
                .and_then(Json::as_str)
                .ok_or_else(|| format!("vector layer {index} needs a `channel`"))?;
            if channel_name != expected_channel.name() {
                return Err(format!(
                    "vector layer {index} must be channel {}, got {channel_name}",
                    expected_channel.name()
                ));
            }
            let layer = parse_u32(record.get("layer"), "vector layer index")? as usize;
            if layer != expected_layer {
                return Err(format!(
                    "vector layer {index} must be layer {expected_layer}, got {layer}"
                ));
            }
            let Some(shapes) = record.get("shapes").and_then(Json::as_array) else {
                return Err(format!("vector layer {index} needs a `shapes` array"));
            };
            let mut parsed = Vec::with_capacity(shapes.len());
            for shape in shapes {
                parsed.push(
                    Shape::from_json(shape, expected_channel)
                        .map_err(|error| format!("vector layer {index}: {error}"))?,
                );
            }
            layers.push(VectorLayer {
                channel: expected_channel,
                layer: expected_layer,
                shapes: parsed,
            });
        }
        let vector = Self {
            next_shape_id,
            layers,
        };
        vector.validate()?;
        Ok(vector)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid_circle() -> ShapeInput {
        ShapeInput::from_json(
            &json!({
                "kind": "circle",
                "center": [0.5, 0.5],
                "radius": 0.1,
                "fill": {"type": "solid", "color": "#ffffff"},
                "opacity": 1.0
            }),
            Channel::Base,
        )
        .expect("circle")
    }

    #[test]
    fn rotated_bounds_use_the_true_extents() {
        let kind = ShapeKind::Ellipse {
            center: [0.5, 0.5],
            radii: [0.5, 0.3],
            rotation: 0.6,
        };
        let bounds = kind.bounds();
        assert!(bounds[0] >= 0.0 && bounds[1] >= 0.0, "{bounds:?}");
        assert!(bounds[2] <= 1.0 && bounds[3] <= 1.0, "{bounds:?}");
        kind.validate().expect("valid rotated ellipse");
        assert!(kind.contains([0.5, 0.5]));
        // A true ellipse stays inside the unit square at 45 degrees too.
        let diagonal = ShapeKind::Ellipse {
            center: [0.5, 0.5],
            radii: [0.5, 0.5],
            rotation: std::f32::consts::FRAC_PI_4,
        };
        diagonal.validate().expect("valid diagonal ellipse");

        let assert_bounds = |kind: ShapeKind, want: [f32; 4]| {
            let bounds = kind.bounds();
            for (got, expected) in bounds.iter().zip(want) {
                assert!((got - expected).abs() < 1e-5, "{bounds:?} != {want:?}");
            }
        };
        assert_bounds(
            ShapeKind::Ellipse {
                center: [0.5, 0.5],
                radii: [0.4, 0.15],
                rotation: std::f32::consts::FRAC_PI_2,
            },
            [0.35, 0.1, 0.65, 0.9],
        );
        assert_bounds(
            ShapeKind::Rect {
                center: [0.5, 0.5],
                half_size: [0.3, 0.1],
                rotation: std::f32::consts::FRAC_PI_2,
            },
            [0.4, 0.2, 0.6, 0.8],
        );
    }

    #[test]
    fn shape_limits_and_id_overflow_change_nothing() {
        let mut vector = VectorPaint::new();
        let inputs: Vec<ShapeInput> = (0..MAX_SHAPES_PER_LAYER).map(|_| solid_circle()).collect();
        let added = vector
            .add_shapes(Channel::Base, 0, &inputs)
            .expect("layer cap");
        assert_eq!(added.len(), MAX_SHAPES_PER_LAYER);
        let before = vector.clone();
        let error = vector
            .add_shapes(Channel::Base, 0, &[solid_circle()])
            .expect_err("layer is full");
        assert!(error.contains("at most 4096 shapes"), "{error}");
        assert_eq!(vector, before);

        // Four full scalar layers hit the 16384 document cap; one more fails.
        let scalar_inputs: Vec<ShapeInput> = (0..MAX_SHAPES_PER_LAYER)
            .map(|_| {
                ShapeInput::from_json(
                    &json!({
                        "kind": "circle",
                        "center": [0.5, 0.5],
                        "radius": 0.1,
                        "fill": {"type": "solid", "value": 0.5},
                        "opacity": 1.0
                    }),
                    Channel::Roughness,
                )
                .expect("scalar circle")
            })
            .collect();
        let mut document_capped = VectorPaint::new();
        for channel in [
            Channel::Roughness,
            Channel::Metalness,
            Channel::Height,
            Channel::Occlusion,
        ] {
            document_capped
                .add_shapes(channel, 0, &scalar_inputs)
                .expect("below document cap");
        }
        assert_eq!(document_capped.shape_count(), MAX_SHAPES_PER_DOCUMENT);
        let error = document_capped
            .add_shapes(Channel::Base, 1, &[solid_circle()])
            .expect_err("document cap");
        assert!(error.contains("at most 16384 shapes"), "{error}");
        assert_eq!(document_capped.shape_count(), MAX_SHAPES_PER_DOCUMENT);

        // Adding past u32::MAX ids fails without changing the vector.
        let mut overflow = VectorPaint {
            next_shape_id: u32::MAX,
            ..VectorPaint::new()
        };
        let before = overflow.clone();
        let error = overflow
            .add_shapes(Channel::Base, 0, &[solid_circle()])
            .expect_err("id overflow");
        assert!(error.contains("u32::MAX"), "{error}");
        assert_eq!(overflow, before);
    }

    fn shape_json(kind: &str, geometry: Json, fill: Json) -> Json {
        let mut out = geometry;
        let object = out.as_object_mut().expect("geometry object");
        object.insert("kind".into(), json!(kind));
        object.insert("fill".into(), fill);
        object.insert("opacity".into(), json!(1.0));
        out
    }

    fn circle_json() -> Json {
        shape_json(
            "circle",
            json!({"center": [0.5, 0.5], "radius": 0.1}),
            json!({"type": "solid", "color": "#ffffff"}),
        )
    }

    fn stored_circle(id: u32) -> Json {
        let mut shape = circle_json();
        shape["id"] = json!(id);
        shape
    }

    fn rect_json(fill: Json) -> Json {
        shape_json(
            "rect",
            json!({"center": [0.5, 0.5], "half_size": [0.25, 0.25], "rotation": 0.0}),
            fill,
        )
    }

    fn assert_contains(error: String, needle: &str) {
        assert!(error.contains(needle), "expected {needle:?} in {error:?}");
    }

    fn shape_error(shape: Json, channel: Channel) -> String {
        ShapeInput::from_json(&shape, channel).expect_err("shape must be refused")
    }

    fn fill_error(fill: Json, channel: Channel) -> String {
        shape_error(rect_json(fill), channel)
    }

    #[test]
    fn geometry_validation_covers_bounds_sizes_rotations_and_polygons() {
        let mut circle = circle_json();
        circle["center"] = json!([1.02, 0.5]);
        assert_contains(
            shape_error(circle, Channel::Base),
            "circle center must stay in 0..=1",
        );
        let mut circle = circle_json();
        circle["radius"] = json!(0.0);
        assert_contains(
            shape_error(circle, Channel::Base),
            "circle radius must be greater than 0.0001",
        );
        let mut circle = circle_json();
        circle["center"] = json!([0.95, 0.5]);
        circle["radius"] = json!(0.1);
        assert_contains(
            shape_error(circle, Channel::Base),
            "circle bounds must stay in 0..=1",
        );

        let ellipse = |radii: [f32; 2], rotation: f32, center: [f32; 2]| {
            shape_json(
                "ellipse",
                json!({"center": center, "radii": radii, "rotation": rotation}),
                json!({"type": "solid", "color": "#ffffff"}),
            )
        };
        assert_contains(
            shape_error(ellipse([0.0, 0.1], 0.0, [0.5, 0.5]), Channel::Base),
            "ellipse radius u must be greater than 0.0001",
        );
        assert_contains(
            shape_error(ellipse([0.1, 0.00005], 0.0, [0.5, 0.5]), Channel::Base),
            "ellipse radius v must be greater than 0.0001",
        );
        assert_contains(
            shape_error(ellipse([0.1, 0.1], 3.2, [0.5, 0.5]), Channel::Base),
            "rotation must be between -pi and pi radians",
        );
        assert_contains(
            shape_error(ellipse([0.2, 0.05], 0.0, [0.85, 0.5]), Channel::Base),
            "ellipse bounds must stay in 0..=1",
        );
        ShapeInput::from_json(&ellipse([0.25, 0.1], PI, [0.5, 0.5]), Channel::Base)
            .expect("rotation at pi");
        ShapeInput::from_json(&ellipse([0.25, 0.1], -PI, [0.5, 0.5]), Channel::Base)
            .expect("rotation at -pi");

        let rect = |size: [f32; 2], rotation: f32, center: [f32; 2]| {
            shape_json(
                "rect",
                json!({"center": center, "half_size": size, "rotation": rotation}),
                json!({"type": "solid", "color": "#ffffff"}),
            )
        };
        assert_contains(
            shape_error(rect([0.1, 0.0], 0.0, [0.5, 0.5]), Channel::Base),
            "rect half size v must be greater than 0.0001",
        );
        assert_contains(
            shape_error(rect([0.1, 0.1], -3.2, [0.5, 0.5]), Channel::Base),
            "rotation must be between -pi and pi radians",
        );
        assert_contains(
            shape_error(rect([0.1, 0.1], 0.5, [0.9, 0.5]), Channel::Base),
            "rect bounds must stay in 0..=1",
        );
        assert_contains(
            shape_error(rect([0.05, 0.15], 0.0, [0.5, 0.9]), Channel::Base),
            "rect bounds must stay in 0..=1",
        );

        let polygon = |points: Vec<[f32; 2]>| {
            shape_json(
                "polygon",
                json!({"points": points}),
                json!({"type": "solid", "color": "#ffffff"}),
            )
        };
        assert_contains(
            shape_error(polygon(vec![[0.2, 0.2], [0.5, 0.8]]), Channel::Base),
            "polygon needs 3 to 64 points, got 2",
        );
        let too_many: Vec<[f32; 2]> = (0..65)
            .map(|index| {
                let angle = index as f32 * std::f32::consts::TAU / 65.0;
                [0.5 + 0.4 * angle.cos(), 0.5 + 0.4 * angle.sin()]
            })
            .collect();
        assert_contains(
            shape_error(polygon(too_many), Channel::Base),
            "polygon needs 3 to 64 points, got 65",
        );
        assert_contains(
            shape_error(
                polygon(vec![[-0.1, 0.2], [0.5, 0.2], [0.5, 0.8]]),
                Channel::Base,
            ),
            "polygon point 0 must stay in 0..=1",
        );
        assert_contains(
            shape_error(
                polygon(vec![[0.2, 0.2], [0.2, 0.2], [0.5, 0.8]]),
                Channel::Base,
            ),
            "polygon has a repeated point",
        );
        assert_contains(
            shape_error(
                polygon(vec![[0.2, 0.2], [0.4, 0.4], [0.6, 0.6]]),
                Channel::Base,
            ),
            "polygon has zero area",
        );
        assert_contains(
            shape_error(
                polygon(vec![[0.2, 0.2], [0.8, 0.8], [0.8, 0.2], [0.2, 0.6]]),
                Channel::Base,
            ),
            "polygon must be a simple contour with no self-intersection",
        );

        // Non-finite values are refused even when they bypass JSON parsing.
        let nan_circle = ShapeKind::Circle {
            center: [f32::NAN, 0.5],
            radius: 0.1,
        };
        assert_contains(
            nan_circle.validate().expect_err("NaN centre"),
            "circle center is not finite",
        );
        let inf_rotation = ShapeKind::Ellipse {
            center: [0.5, 0.5],
            radii: [0.2, 0.1],
            rotation: f32::INFINITY,
        };
        assert_contains(
            inf_rotation.validate().expect_err("infinite rotation"),
            "rotation must be between -pi and pi radians",
        );
        let inf_rect = ShapeKind::Rect {
            center: [0.5, 0.5],
            half_size: [f32::INFINITY, 0.1],
            rotation: 0.0,
        };
        assert_contains(
            inf_rect.validate().expect_err("infinite half size"),
            "rect half size u must be greater than 0.0001",
        );
        let nan_opacity = ShapeInput {
            kind: ShapeKind::Circle {
                center: [0.5, 0.5],
                radius: 0.1,
            },
            fill: Fill::Solid(Value::Color([255, 255, 255])),
            opacity: f32::NAN,
        };
        assert_contains(
            nan_opacity
                .validate(Channel::Base)
                .expect_err("NaN opacity"),
            "shape opacity must be between 0 and 1",
        );
    }

    #[test]
    fn geometry_contains_uses_rotation_and_nonzero_polygon_winding() {
        let rect = ShapeKind::Rect {
            center: [0.5, 0.5],
            half_size: [0.2, 0.1],
            rotation: PI / 2.0,
        };
        assert!(rect.contains([0.5, 0.65]), "rotated rect extends along v");
        assert!(
            !rect.contains([0.65, 0.5]),
            "rotated rect is narrow along u"
        );
        assert!(rect.contains([0.5, 0.5]));
        let ellipse = ShapeKind::Ellipse {
            center: [0.5, 0.5],
            radii: [0.3, 0.1],
            rotation: PI / 2.0,
        };
        assert!(ellipse.contains([0.5, 0.75]));
        assert!(!ellipse.contains([0.75, 0.5]));
        let circle = ShapeKind::Circle {
            center: [0.5, 0.5],
            radius: 0.2,
        };
        assert!(
            circle.contains([0.7, 0.5]),
            "a point on the circle is inside"
        );
        assert!(!circle.contains([0.71, 0.5]));
        // Concave L shape: nonzero winding works in either direction.
        let points = vec![
            [0.1, 0.1],
            [0.9, 0.1],
            [0.9, 0.4],
            [0.4, 0.4],
            [0.4, 0.9],
            [0.1, 0.9],
        ];
        for points in [points.clone(), points.into_iter().rev().collect()] {
            let kind = ShapeKind::Polygon { points };
            kind.validate().expect("simple concave polygon");
            assert!(kind.contains([0.2, 0.8]), "inside the upright arm");
            assert!(kind.contains([0.7, 0.2]), "inside the base arm");
            assert!(!kind.contains([0.7, 0.7]), "outside the notch");
            assert!(!kind.contains([0.05, 0.05]));
            assert_eq!(kind.bounds(), [0.1, 0.1, 0.9, 0.9]);
        }
    }

    #[test]
    fn sample_mask_matches_contains_on_the_4x4_grid() {
        let kinds = [
            ShapeKind::Circle {
                center: [0.37, 0.52],
                radius: 0.123,
            },
            ShapeKind::Ellipse {
                center: [0.44, 0.49],
                radii: [0.27, 0.11],
                rotation: 0.7,
            },
            ShapeKind::Rect {
                center: [0.51, 0.43],
                half_size: [0.19, 0.08],
                rotation: -0.9,
            },
            ShapeKind::Polygon {
                points: vec![[0.1, 0.1], [0.9, 0.1], [0.66, 0.5], [0.9, 0.9], [0.1, 0.9]],
            },
            ShapeKind::Polygon {
                points: vec![
                    [0.15, 0.2],
                    [0.8, 0.15],
                    [0.85, 0.85],
                    [0.5, 0.55],
                    [0.2, 0.8],
                ],
            },
            ShapeKind::Polygon {
                points: vec![[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]],
            },
        ];
        for (kind_index, kind) in kinds.iter().enumerate() {
            kind.validate().expect("valid shape kind");
            let shape = Shape {
                id: 1,
                kind: kind.clone(),
                fill: Fill::Solid(Value::Color([255, 255, 255])),
                opacity: 1.0,
            };
            let bounds = kind.bounds();
            for resolution in [8u32, 13, 64] {
                let step = 1.0 / resolution as f32;
                let res = resolution as i32;
                let x0 = ((bounds[0] * resolution as f32).floor() as i32 - 2).max(0);
                let x1 = ((bounds[2] * resolution as f32).ceil() as i32 + 2).min(res);
                let y0 = ((bounds[1] * resolution as f32).floor() as i32 - 2).max(0);
                let y1 = ((bounds[3] * resolution as f32).ceil() as i32 + 2).min(res);
                for y in y0..y1 {
                    for x in x0..x1 {
                        let center = [
                            (x as f32 + 0.5) / resolution as f32,
                            (y as f32 + 0.5) / resolution as f32,
                        ];
                        let mut expected = 0u16;
                        for (sy, &offset_y) in SAMPLE_OFFSETS.iter().enumerate() {
                            for (sx, &offset_x) in SAMPLE_OFFSETS.iter().enumerate() {
                                let uv = [center[0] + offset_x * step, center[1] + offset_y * step];
                                if kind.contains(uv) {
                                    expected |= 1 << (sy * 4 + sx);
                                }
                            }
                        }
                        assert_eq!(
                            shape.sample_mask_at(center, resolution),
                            expected,
                            "kind {kind_index} at resolution {resolution}, pixel ({x}, {y})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn fill_validation_checks_keys_values_and_gradient_stops() {
        let mut colored = rect_json(json!({"type": "solid", "color": "#AaBbCc"}));
        colored["opacity"] = json!(0.5);
        let input = ShapeInput::from_json(&colored, Channel::Base).expect("color shape");
        assert_eq!(input.fill, Fill::Solid(Value::Color([0xaa, 0xbb, 0xcc])));
        assert_eq!(input.opacity, 0.5);
        let mut default_opacity = rect_json(json!({"type": "solid", "value": 0.25}));
        default_opacity
            .as_object_mut()
            .expect("shape object")
            .remove("opacity");
        let input =
            ShapeInput::from_json(&default_opacity, Channel::Roughness).expect("scalar shape");
        assert_eq!(input.fill, Fill::Solid(Value::Scalar(0.25)));
        assert_eq!(input.opacity, 1.0);
        assert_eq!(input.fill.value_at([0.5, 0.5]).rgb(), [64, 64, 64]);

        for color in [
            json!("ffffff"),
            json!("#fff"),
            json!("#12345g"),
            json!(12),
            json!(null),
        ] {
            assert_contains(
                fill_error(json!({"type": "solid", "color": color}), Channel::Base),
                "fill color must be a #rrggbb string",
            );
        }
        for value in [json!(1.1), json!(-0.1)] {
            assert_contains(
                fill_error(json!({"type": "solid", "value": value}), Channel::Roughness),
                "solid fill value must be between 0 and 1",
            );
        }
        assert_contains(
            fill_error(json!({"type": "solid", "value": 0.5}), Channel::Base),
            "fill must use `color`, not `value`, for channel base",
        );
        assert_contains(
            fill_error(
                json!({"type": "solid", "color": "#ffffff", "value": 0.5}),
                Channel::Base,
            ),
            "fill must use `color`, not `value`, for channel base",
        );
        assert_contains(
            fill_error(
                json!({"type": "solid", "color": "#ffffff"}),
                Channel::Roughness,
            ),
            "fill must use `value`, not `color`, for channel roughness",
        );
        assert_contains(
            fill_error(json!({"type": "solid", "value": "0.5"}), Channel::Roughness),
            "fill must use `value`, not `color`, for channel roughness",
        );
        assert_contains(
            fill_error(json!({"type": "solid"}), Channel::Base),
            "fill is missing `color`",
        );
        assert_contains(
            fill_error(json!({"type": "solid"}), Channel::Roughness),
            "fill is missing `value`",
        );
        assert_contains(
            fill_error(json!("not an object"), Channel::Base),
            "fill must be a JSON object",
        );
        assert_contains(
            fill_error(json!({"color": "#ffffff"}), Channel::Base),
            "fill needs a `type` string",
        );
        assert_contains(
            fill_error(json!({"type": "stroke", "color": "#ffffff"}), Channel::Base),
            "unknown fill type: stroke",
        );
        assert_contains(
            fill_error(
                json!({"type": "solid", "color": "#ffffff", "opacity": 0.5}),
                Channel::Base,
            ),
            "unknown solid fill field: opacity",
        );

        let two_stops = json!([
            {"at": 0.0, "color": "#000000"},
            {"at": 1.0, "color": "#ffffff"}
        ]);
        let linear = |from: [f32; 2], to: [f32; 2], stops: Json| json!({"type": "linear", "from": from, "to": to, "stops": stops});
        assert_contains(
            fill_error(
                linear([0.2, 0.2], [0.2, 0.2], two_stops.clone()),
                Channel::Base,
            ),
            "linear fill endpoints must be at least 0.0001 apart",
        );
        assert_contains(
            fill_error(
                linear([0.0, 1.2], [0.5, 0.5], two_stops.clone()),
                Channel::Base,
            ),
            "linear fill start must stay in 0..=1",
        );
        assert_contains(
            fill_error(
                linear([0.2, 0.2], [0.5, -0.1], two_stops.clone()),
                Channel::Base,
            ),
            "linear fill end must stay in 0..=1",
        );
        assert_contains(
            fill_error(
                json!({"type": "linear", "to": [0.5, 0.5], "stops": two_stops}),
                Channel::Base,
            ),
            "linear fill is missing `from`",
        );
        assert_contains(
            fill_error(
                json!({"type": "linear", "from": [0.2, 0.2], "stops": two_stops}),
                Channel::Base,
            ),
            "linear fill is missing `to`",
        );
        assert_contains(
            fill_error(
                json!({"type": "linear", "from": [0.2, 0.2], "to": [0.5, 0.5]}),
                Channel::Base,
            ),
            "gradient is missing `stops`",
        );
        assert_contains(
            fill_error(
                json!({"type": "linear", "from": [0.2, 0.2], "to": [0.5, 0.5], "stops": two_stops, "extra": 1}),
                Channel::Base,
            ),
            "unknown linear fill field: extra",
        );

        let radial = |center: [f32; 2], radius: f32, stops: Json| json!({"type": "radial", "center": center, "radius": radius, "stops": stops});
        let radial_stops = json!([
            {"at": 0.0, "value": 0.0},
            {"at": 1.0, "value": 1.0}
        ]);
        for radius in [0.0, 0.00005, 1.01] {
            assert_contains(
                fill_error(
                    radial([0.5, 0.5], radius, radial_stops.clone()),
                    Channel::Roughness,
                ),
                "radial fill radius must be greater than 0.0001 and at most 1",
            );
        }
        assert_contains(
            fill_error(
                radial([-0.1, 0.5], 0.25, radial_stops.clone()),
                Channel::Roughness,
            ),
            "radial fill centre must stay in 0..=1",
        );
        assert_contains(
            fill_error(
                json!({"type": "radial", "center": [0.5, 0.5], "stops": radial_stops}),
                Channel::Roughness,
            ),
            "radial fill is missing `radius`",
        );
        assert_contains(
            fill_error(
                json!({"type": "radial", "center": [0.5, 0.5], "radius": 0.25, "stops": radial_stops, "extra": 1}),
                Channel::Roughness,
            ),
            "unknown radial fill field: extra",
        );

        let linear_stops = |stops: Vec<Json>| json!({"type": "linear", "from": [0.2, 0.5], "to": [0.8, 0.5], "stops": stops});
        let stop = |at: f32, color: &str| json!({"at": at, "color": color});
        assert_contains(
            fill_error(linear_stops(vec![stop(0.0, "#000000")]), Channel::Base),
            "gradient needs 2 to 8 stops, got 1",
        );
        let nine: Vec<Json> = (0..9)
            .map(|index| stop(index as f32 / 8.0, "#000000"))
            .collect();
        assert_contains(
            fill_error(linear_stops(nine), Channel::Base),
            "gradient needs 2 to 8 stops, got 9",
        );
        assert_contains(
            fill_error(
                json!({"type": "linear", "from": [0.2, 0.5], "to": [0.8, 0.5], "stops": "bad"}),
                Channel::Base,
            ),
            "gradient stops must be an array",
        );
        assert_contains(
            fill_error(
                linear_stops(vec![json!("bad"), stop(1.0, "#ffffff")]),
                Channel::Base,
            ),
            "gradient stop must be a JSON object",
        );
        assert_contains(
            fill_error(
                linear_stops(vec![json!({"color": "#000000"}), stop(1.0, "#ffffff")]),
                Channel::Base,
            ),
            "gradient stop is missing `at`",
        );
        assert_contains(
            fill_error(
                linear_stops(vec![
                    json!({"at": "zero", "color": "#000000"}),
                    stop(1.0, "#ffffff"),
                ]),
                Channel::Base,
            ),
            "gradient stop position must be a number",
        );
        assert_contains(
            fill_error(
                linear_stops(vec![stop(-0.1, "#000000"), stop(1.0, "#ffffff")]),
                Channel::Base,
            ),
            "gradient stop position must be between 0 and 1",
        );
        assert_contains(
            fill_error(
                linear_stops(vec![stop(0.0, "#000000"), stop(1.1, "#ffffff")]),
                Channel::Base,
            ),
            "gradient stop position must be between 0 and 1",
        );
        assert_contains(
            fill_error(
                linear_stops(vec![stop(0.1, "#000000"), stop(1.0, "#ffffff")]),
                Channel::Base,
            ),
            "gradient first stop must be at 0",
        );
        assert_contains(
            fill_error(
                linear_stops(vec![stop(0.0, "#000000"), stop(0.9, "#ffffff")]),
                Channel::Base,
            ),
            "gradient last stop must be at 1",
        );
        let tie = vec![
            stop(0.0, "#000000"),
            stop(0.5, "#ffffff"),
            stop(0.5, "#444444"),
            stop(1.0, "#000000"),
        ];
        assert_contains(
            fill_error(linear_stops(tie), Channel::Base),
            "gradient stop positions must strictly increase",
        );
        let reverse = vec![
            stop(0.0, "#000000"),
            stop(0.6, "#ffffff"),
            stop(0.4, "#444444"),
            stop(1.0, "#000000"),
        ];
        assert_contains(
            fill_error(linear_stops(reverse), Channel::Base),
            "gradient stop positions must strictly increase",
        );
        assert_contains(
            fill_error(
                linear_stops(vec![
                    json!({"at": 0.0, "color": "#000000", "opacity": 0.5}),
                    stop(1.0, "#ffffff"),
                ]),
                Channel::Base,
            ),
            "unknown gradient stop field: opacity",
        );
        assert_contains(
            fill_error(
                linear_stops(vec![stop(0.0, "#000000"), json!({"at": 1.0, "value": 0.5})]),
                Channel::Base,
            ),
            "gradient stop must use `color`, not `value`, for channel base",
        );
        assert_contains(
            fill_error(
                linear_stops(vec![stop(0.0, "#000000"), json!({"at": 1.0})]),
                Channel::Base,
            ),
            "gradient stop is missing `color`",
        );
        assert_contains(
            fill_error(
                linear_stops(vec![stop(0.0, "#000000"), stop(1.0, "#12345")]),
                Channel::Base,
            ),
            "fill color must be a #rrggbb string",
        );
        assert_contains(
            fill_error(
                linear_stops(vec![
                    json!({"at": 0.0, "value": 0.0}),
                    json!({"at": 1.0, "value": 1.5}),
                ]),
                Channel::Roughness,
            ),
            "gradient stop value must be between 0 and 1",
        );
        assert_contains(
            fill_error(
                linear_stops(vec![
                    json!({"at": 0.0, "value": 0.0}),
                    json!({"at": 1.0, "color": "#ffffff"}),
                ]),
                Channel::Roughness,
            ),
            "gradient stop must use `value`, not `color`, for channel roughness",
        );

        let mut bad_opacity = rect_json(json!({"type": "solid", "color": "#ffffff"}));
        for opacity in [json!(-0.1), json!(1.1)] {
            bad_opacity["opacity"] = opacity;
            assert_contains(
                shape_error(bad_opacity.clone(), Channel::Base),
                "shape opacity must be between 0 and 1",
            );
        }
        bad_opacity["opacity"] = json!("half");
        assert_contains(
            shape_error(bad_opacity, Channel::Base),
            "shape opacity must be a number",
        );
    }

    #[test]
    fn gradient_values_interpolate_and_clamp_outside_the_range() {
        let linear = Fill::from_json(
            &json!({
                "type": "linear",
                "from": [0.25, 0.25],
                "to": [0.75, 0.75],
                "stops": [
                    {"at": 0.0, "color": "#000000"},
                    {"at": 1.0, "color": "#ffffff"}
                ]
            }),
            Channel::Base,
        )
        .expect("linear fill");
        assert_eq!(linear.value_at([0.25, 0.25]), Value::Color([0, 0, 0]));
        assert_eq!(linear.value_at([0.5, 0.5]), Value::Color([128, 128, 128]));
        assert_eq!(linear.value_at([0.75, 0.75]), Value::Color([255, 255, 255]));
        assert_eq!(
            linear.value_at([0.0, 0.0]),
            Value::Color([0, 0, 0]),
            "below the start clamps"
        );
        assert_eq!(
            linear.value_at([1.0, 1.0]),
            Value::Color([255, 255, 255]),
            "past the end clamps"
        );
        // Off-axis points use the projection along the gradient direction.
        assert_eq!(linear.value_at([0.6, 0.4]), Value::Color([128, 128, 128]));
        assert_eq!(linear.value_at([0.75, 0.25]), Value::Color([128, 128, 128]));
        assert_eq!(linear.value_at([0.0, 0.25]), Value::Color([0, 0, 0]));
        assert_eq!(linear.value_at([1.0, 0.75]), Value::Color([255, 255, 255]));

        let radial = Fill::from_json(
            &json!({
                "type": "radial",
                "center": [0.5, 0.5],
                "radius": 0.25,
                "stops": [
                    {"at": 0.0, "value": 0.0},
                    {"at": 1.0, "value": 1.0}
                ]
            }),
            Channel::Height,
        )
        .expect("radial fill");
        assert_eq!(radial.value_at([0.5, 0.5]), Value::Scalar(0.0));
        assert_eq!(radial.value_at([0.625, 0.5]), Value::Scalar(0.5));
        assert_eq!(radial.value_at([0.5, 0.375]), Value::Scalar(0.5));
        assert_eq!(radial.value_at([0.75, 0.5]), Value::Scalar(1.0));
        assert_eq!(
            radial.value_at([0.0, 0.0]),
            Value::Scalar(1.0),
            "far outside clamps to the last stop"
        );

        assert_eq!(Value::Scalar(0.25).rgb(), [64, 64, 64]);
        assert_eq!(Value::Scalar(0.5).rgb(), [128, 128, 128]);
        assert_eq!(Value::Scalar(2.0).rgb(), [255, 255, 255]);
        assert_eq!(Value::Scalar(-1.0).rgb(), [0, 0, 0]);
        assert_eq!(Value::Color([1, 2, 3]).rgb(), [1, 2, 3]);
        assert!(!Value::Scalar(0.5).matches_channel(Channel::Base));
        assert!(Value::Scalar(0.5).matches_channel(Channel::Roughness));
        assert!(Value::Color([0, 0, 0]).matches_channel(Channel::Emissive));
        assert!(!Value::Color([0, 0, 0]).matches_channel(Channel::Height));
    }

    #[test]
    fn vector_source_validation_refuses_bad_records_layers_and_ids() {
        let empty = VectorPaint::new();
        let canonical = empty.to_json();
        assert_eq!(
            VectorPaint::from_json(&canonical).expect("empty source"),
            empty
        );
        let check_source = |mutate: &dyn Fn(&mut Json), needle: &str| {
            let mut value = canonical.clone();
            mutate(&mut value);
            let error = VectorPaint::from_json(&value).expect_err("bad vector source");
            assert_contains(error, needle);
        };

        check_source(
            &|value| {
                value.as_object_mut().expect("source").remove("version");
            },
            "vector.json needs `version`",
        );
        check_source(
            &|value| value["version"] = json!(2),
            "unsupported vector.json version: 2",
        );
        check_source(
            &|value| value["version"] = json!("1"),
            "vector.json version must be an integer",
        );
        check_source(
            &|value| value["extra"] = json!(true),
            "unknown vector.json field: extra",
        );
        check_source(
            &|value| {
                value
                    .as_object_mut()
                    .expect("source")
                    .remove("next_shape_id");
            },
            "vector.json next_shape_id is missing",
        );
        check_source(
            &|value| value["next_shape_id"] = json!(0),
            "vector.json next_shape_id must be at least 1",
        );
        check_source(
            &|value| value["next_shape_id"] = json!(-1),
            "vector.json next_shape_id must be a non-negative integer",
        );
        check_source(
            &|value| value["next_shape_id"] = json!(4_294_967_296u64),
            "vector.json next_shape_id is too large",
        );
        check_source(
            &|value| value["layers"] = json!("bad"),
            "vector.json needs a `layers` array",
        );
        check_source(
            &|value| {
                value["layers"].as_array_mut().expect("layers").pop();
            },
            "vector.json needs 18 layer records, got 17",
        );
        check_source(
            &|value| value["layers"][0] = json!("bad"),
            "vector layer 0 must be a JSON object",
        );
        check_source(
            &|value| value["layers"][0]["extra"] = json!(1),
            "unknown vector layer field: extra",
        );
        check_source(
            &|value| {
                value["layers"][0]
                    .as_object_mut()
                    .expect("layer")
                    .remove("channel");
            },
            "vector layer 0 needs a `channel`",
        );
        check_source(
            &|value| value["layers"][0]["channel"] = json!("roughness"),
            "vector layer 0 must be channel base, got roughness",
        );
        check_source(
            &|value| value["layers"][0]["layer"] = json!(1),
            "vector layer 0 must be layer 0, got 1",
        );
        check_source(
            &|value| value["layers"][0]["layer"] = json!(-1),
            "vector layer index must be a non-negative integer",
        );
        check_source(
            &|value| value["layers"][0]["shapes"] = json!("bad"),
            "vector layer 0 needs a `shapes` array",
        );

        let mut valid = canonical.clone();
        valid["next_shape_id"] = json!(2);
        valid["layers"][0]["shapes"] = json!([stored_circle(1)]);
        let parsed = VectorPaint::from_json(&valid).expect("one shape source");
        assert_eq!(parsed.shape_count(), 1);
        assert_eq!(parsed.next_shape_id(), 2);
        assert_eq!(
            VectorPaint::from_json(&parsed.to_json()).expect("round-trip source"),
            parsed
        );

        let check_shape = |mutate: &dyn Fn(&mut Json), needle: &str| {
            let mut value = valid.clone();
            mutate(&mut value["layers"][0]["shapes"][0]);
            let error = VectorPaint::from_json(&value).expect_err("bad shape source");
            assert_contains(error, needle);
        };
        check_shape(
            &|shape| {
                shape.as_object_mut().expect("shape").remove("id");
            },
            "vector layer 0: shape id is missing",
        );
        check_shape(
            &|shape| shape["id"] = json!(1.5),
            "shape id must be a non-negative integer",
        );
        check_shape(
            &|shape| shape["id"] = json!(4_294_967_296u64),
            "shape id is too large",
        );
        check_shape(
            &|shape| shape["id"] = json!(0),
            "shape id must be at least 1",
        );
        check_shape(
            &|shape| shape["extra"] = json!(true),
            "vector layer 0: unknown shape field: extra",
        );
        check_shape(
            &|shape| shape["kind"] = json!("triangle"),
            "vector layer 0: unknown shape kind: triangle",
        );
        check_shape(
            &|shape| shape["fill"] = json!("bad"),
            "vector layer 0: fill must be a JSON object",
        );

        let mut future = valid.clone();
        future["next_shape_id"] = json!(1);
        assert_contains(
            VectorPaint::from_json(&future).expect_err("id must be below next_shape_id"),
            "shape id 1 must be less than next_shape_id 1",
        );
        let mut duplicate = valid.clone();
        duplicate["layers"][1]["shapes"] = json!([stored_circle(1)]);
        assert_contains(
            VectorPaint::from_json(&duplicate).expect_err("duplicate id"),
            "duplicate shape id: 1",
        );

        // A linear gradient record survives a strict round trip through JSON.
        let mut rich = canonical.clone();
        rich["next_shape_id"] = json!(2);
        rich["layers"][0]["shapes"] = json!([{
            "id": 1,
            "kind": "rect",
            "center": [0.5, 0.5],
            "half_size": [0.2, 0.1],
            "rotation": 0.0,
            "fill": {
                "type": "linear",
                "from": [0.25, 0.5],
                "to": [0.75, 0.5],
                "stops": [
                    {"at": 0.0, "color": "#e8c547"},
                    {"at": 1.0, "color": "#b2452d"}
                ]
            },
            "opacity": 0.75
        }]);
        let rich_parsed = VectorPaint::from_json(&rich).expect("linear source");
        assert_eq!(
            VectorPaint::from_json(&rich_parsed.to_json()).expect("round-trip linear source"),
            rich_parsed
        );
        let stored = &rich_parsed.layers()[0].shapes[0];
        assert_eq!(stored.id, 1);
        assert_eq!(stored.opacity, 0.75);
        match &stored.fill {
            Fill::Linear { from, to, stops } => {
                assert_eq!(from, &[0.25, 0.5]);
                assert_eq!(to, &[0.75, 0.5]);
                assert_eq!(stops.len(), 2);
                assert_eq!(stops[0].value, Value::Color([0xe8, 0xc5, 0x47]));
                assert_eq!(stops[1].value, Value::Color([0xb2, 0x45, 0x2d]));
            }
            other => panic!("unexpected fill: {other:?}"),
        }

        let mut vector = VectorPaint::new();
        let id = vector
            .add_shapes(Channel::Base, 0, &[solid_circle()])
            .expect("add shape")[0];
        assert_eq!(id, 1);
        let mut duplicate_id = vector.clone();
        let copy = duplicate_id.layers[0].shapes[0].clone();
        duplicate_id.layers[1].shapes.push(copy);
        assert_contains(
            duplicate_id.validate().expect_err("duplicate id"),
            "duplicate shape id: 1",
        );
        let mut future_id = vector.clone();
        let next = future_id.next_shape_id;
        future_id.layers[0].shapes[0].id = next;
        assert_contains(
            future_id.validate().expect_err("future id"),
            &format!("shape id {next} must be less than next_shape_id {next}"),
        );
        let mut zero_id = vector.clone();
        zero_id.layers[0].shapes[0].id = 0;
        assert_contains(
            zero_id.validate().expect_err("zero id"),
            "shape id must be at least 1",
        );
        let mut zero_next = vector.clone();
        zero_next.next_shape_id = 0;
        assert_contains(
            zero_next.validate().expect_err("zero next id"),
            "vector next_shape_id must be at least 1",
        );
        let mut swapped = vector.clone();
        swapped.layers.swap(0, 1);
        assert_contains(
            swapped.validate().expect_err("swapped layers"),
            "vector layer 0 must be base layer 0",
        );
        let mut short = vector.clone();
        short.layers.pop();
        assert_contains(
            short.validate().expect_err("short layer list"),
            "vector paint needs 18 layers, got 17",
        );
        assert!(vector.validate().is_ok());

        let with_id = stored_circle(7);
        assert_eq!(
            Shape::from_json(&with_id, Channel::Base)
                .expect("stored shape")
                .id,
            7
        );
        assert_contains(
            ShapeInput::from_json(&with_id, Channel::Base).expect_err("input has no id"),
            "unknown shape field: id",
        );
        assert_contains(
            Shape::from_json(&circle_json(), Channel::Base).expect_err("stored shape needs id"),
            "shape id is missing",
        );
    }
}
