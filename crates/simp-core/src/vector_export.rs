//! Vector UVs folder export: UV layout SVG, one SVG per non-empty layer,
//! export manifest and a 256 px base-colour preview.

use std::path::Path;

use serde_json::{Value as Json, json};

use crate::mesh::Mesh;
use crate::paint::vector::{Fill, Shape, ShapeKind, Value, color_text};
use crate::paint::{Channel, LAYER_COUNT, Paint, preview_png_256};

/// UV layout SVG file name.
pub const UV_SVG: &str = "uv.svg";
/// Export manifest file name.
pub const MANIFEST_JSON: &str = "vector.json";
/// Preview thumbnail file name.
pub const PREVIEW_PNG: &str = "preview.png";

fn trim_fixed(text: String) -> String {
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

fn fmt_fixed(value: f32, digits: usize) -> String {
    if value == 0.0 || !value.is_finite() {
        return "0".to_string();
    }
    trim_fixed(format!("{value:.digits$}"))
}

/// SVG number with up to 6 fractional digits, trailing zeros removed.
pub fn fmt_number(value: f32) -> String {
    fmt_fixed(value, 6)
}

/// Rotation in degrees with up to 4 fractional digits.
pub fn fmt_degrees(radians: f32) -> String {
    fmt_fixed(radians * 180.0 / std::f32::consts::PI, 4)
}

/// Scalar value as a grey `rgb(p%, p%, p%)` colour.
pub fn scalar_color(value: f32) -> String {
    let percent = fmt_fixed(value.clamp(0.0, 1.0) * 100.0, 3);
    format!("rgb({percent}%, {percent}%, {percent}%)")
}

fn layer_file_name(channel: Channel, layer: usize) -> String {
    format!("layers/{}/{}.svg", channel.name(), layer)
}

fn paint_color(value: Value) -> String {
    match value {
        Value::Color(rgb) => color_text(rgb),
        Value::Scalar(number) => scalar_color(number),
    }
}

fn point_text(point: [f32; 2]) -> String {
    format!("{},{}", fmt_number(point[0]), fmt_number(point[1]))
}

fn uv_svg(mesh: &Mesh, paint: &Paint) -> Result<String, String> {
    let tri = mesh.try_to_triangles()?;
    let uvs: Vec<[f32; 2]> = paint
        .uv()
        .faces
        .iter()
        .flat_map(|face| face.iter().copied())
        .collect();
    let mut out = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1 1\">\n");
    for triangle in tri.indices.as_chunks::<3>().0 {
        let mut points = Vec::with_capacity(3);
        for &index in triangle {
            let uv = uvs
                .get(index as usize)
                .ok_or_else(|| "UV layout does not match the mesh triangles".to_string())?;
            points.push(point_text(*uv));
        }
        out.push_str(&format!(
            "  <polygon points=\"{}\" fill=\"#808080\" fill-opacity=\"0.35\"/>\n",
            points.join(" ")
        ));
    }
    out.push_str("</svg>\n");
    Ok(out)
}

fn gradient_stops(stops: &[crate::paint::GradientStop]) -> String {
    let mut out = String::new();
    for stop in stops {
        out.push_str(&format!(
            "      <stop offset=\"{}\" stop-color=\"{}\"/>\n",
            fmt_number(stop.at),
            paint_color(stop.value)
        ));
    }
    out
}

fn shape_fill(shape: &Shape, defs: &mut String) -> String {
    match &shape.fill {
        Fill::Solid(value) => format!("fill=\"{}\"", paint_color(*value)),
        Fill::Linear { from, to, stops } => {
            let id = format!("grad-{}", shape.id);
            defs.push_str(&format!(
                "    <linearGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">\n{    }</linearGradient>\n",
                fmt_number(from[0]),
                fmt_number(from[1]),
                fmt_number(to[0]),
                fmt_number(to[1]),
                gradient_stops(stops)
            ));
            format!("fill=\"url(#{id})\"")
        }
        Fill::Radial {
            center,
            radius,
            stops,
        } => {
            let id = format!("grad-{}", shape.id);
            defs.push_str(&format!(
                "    <radialGradient id=\"{id}\" gradientUnits=\"userSpaceOnUse\" cx=\"{}\" cy=\"{}\" r=\"{}\">\n{    }</radialGradient>\n",
                fmt_number(center[0]),
                fmt_number(center[1]),
                fmt_number(*radius),
                gradient_stops(stops)
            ));
            format!("fill=\"url(#{id})\"")
        }
    }
}

fn layer_svg(shapes: &[Shape]) -> String {
    let mut defs = String::new();
    let mut body = String::new();
    for shape in shapes {
        let fill = shape_fill(shape, &mut defs);
        let opacity = fmt_number(shape.opacity);
        match &shape.kind {
            ShapeKind::Circle { center, radius } => {
                body.push_str(&format!(
                    "  <circle cx=\"{}\" cy=\"{}\" r=\"{}\" {fill} fill-opacity=\"{opacity}\"/>\n",
                    fmt_number(center[0]),
                    fmt_number(center[1]),
                    fmt_number(*radius)
                ));
            }
            ShapeKind::Ellipse {
                center,
                radii,
                rotation,
            } => {
                body.push_str(&format!(
                    "  <ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" transform=\"rotate({} {} {})\" {fill} fill-opacity=\"{opacity}\"/>\n",
                    fmt_number(center[0]),
                    fmt_number(center[1]),
                    fmt_number(radii[0]),
                    fmt_number(radii[1]),
                    fmt_degrees(*rotation),
                    fmt_number(center[0]),
                    fmt_number(center[1])
                ));
            }
            ShapeKind::Rect {
                center,
                half_size,
                rotation,
            } => {
                body.push_str(&format!(
                    "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" transform=\"rotate({} {} {})\" {fill} fill-opacity=\"{opacity}\"/>\n",
                    fmt_number(center[0] - half_size[0]),
                    fmt_number(center[1] - half_size[1]),
                    fmt_number(half_size[0] * 2.0),
                    fmt_number(half_size[1] * 2.0),
                    fmt_degrees(*rotation),
                    fmt_number(center[0]),
                    fmt_number(center[1])
                ));
            }
            ShapeKind::Polygon { points } => {
                let points: Vec<String> = points.iter().map(|point| point_text(*point)).collect();
                body.push_str(&format!(
                    "  <polygon points=\"{}\" {fill} fill-opacity=\"{opacity}\"/>\n",
                    points.join(" ")
                ));
            }
        }
    }
    let mut out = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1 1\">\n");
    if !defs.is_empty() {
        out.push_str("  <defs>\n");
        out.push_str(&defs);
        out.push_str("  </defs>\n");
    }
    out.push_str(&body);
    out.push_str("</svg>\n");
    out
}

/// Build the export manifest JSON.
pub fn manifest(paint: &Paint) -> Result<Json, String> {
    let layers = paint.vector_source().layers();
    let mut records = Vec::with_capacity(layers.len());
    for record in layers {
        let layer = paint
            .layer(record.channel, record.layer)
            .ok_or_else(|| "Vector paint layer metadata is missing".to_string())?;
        let svg = if record.shapes.is_empty() {
            Json::Null
        } else {
            json!(layer_file_name(record.channel, record.layer))
        };
        records.push(json!({
            "channel": record.channel.name(),
            "layer": record.layer,
            "name": layer.name,
            "blend": layer.blend.name(),
            "opacity": layer.opacity,
            "shapes": record.shapes.iter().map(Shape::to_json).collect::<Vec<_>>(),
            "svg": svg,
        }));
    }
    let uv = serde_json::to_value(paint.uv())
        .map_err(|e| format!("cannot write vector UV manifest: {e}"))?;
    Ok(json!({
        "format": "simp-vector-uvs",
        "version": 1,
        "uv": uv,
        "layers": records,
    }))
}

/// Write the Vector UVs folder with `uv.svg`, one SVG per non-empty layer,
/// `vector.json` and `preview.png`. The destination must not exist or must be
/// empty; a failed export leaves it untouched.
pub fn write_folder(path: &Path, mesh: &Mesh, paint: &Paint) -> Result<Vec<String>, String> {
    crate::export_loss::vector_uvs_available(paint)?;
    paint.validate(mesh)?;
    let uv = uv_svg(mesh, paint)?;
    let mut layer_files: Vec<(String, String)> = Vec::new();
    for channel in Channel::ALL {
        for layer_index in 0..LAYER_COUNT {
            let Some(shapes) = paint.vector_source().shapes(channel, layer_index) else {
                continue;
            };
            if shapes.is_empty() {
                continue;
            }
            layer_files.push((layer_file_name(channel, layer_index), layer_svg(shapes)));
        }
    }
    let manifest_text = serde_json::to_string_pretty(&manifest(paint)?)
        .map_err(|e| format!("cannot write vector UV manifest: {e}"))?;
    let preview = preview_png_256(paint)?;

    let mut files = Vec::with_capacity(layer_files.len() + 3);
    files.push(UV_SVG.to_string());
    for (name, _) in &layer_files {
        files.push(name.clone());
    }
    files.push(MANIFEST_JSON.to_string());
    files.push(PREVIEW_PNG.to_string());

    let existed = path.exists();
    if existed {
        let meta = std::fs::metadata(path)
            .map_err(|e| format!("cannot inspect {}: {e}", path.display()))?;
        if !meta.is_dir() {
            return Err(format!(
                "Vector UVs output path is not a folder: {}",
                path.display()
            ));
        }
        let mut entries =
            std::fs::read_dir(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        if entries.next().is_some() {
            return Err(format!(
                "Vector UVs output folder must not exist or must be empty: {}",
                path.display()
            ));
        }
    }
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    if !parent.as_os_str().is_empty() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("bad export path: {}", path.display()))?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    let staging = parent.join(format!(".{name}.tmp-{}-{stamp}", std::process::id()));
    let write_staging = || -> Result<(), String> {
        std::fs::create_dir_all(staging.join("layers"))
            .map_err(|e| format!("cannot create {}: {e}", staging.display()))?;
        std::fs::write(staging.join(UV_SVG), uv.as_bytes())
            .map_err(|e| format!("cannot write {}: {e}", staging.join(UV_SVG).display()))?;
        for (name, text) in &layer_files {
            let target = staging.join(name);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
            }
            std::fs::write(&target, text.as_bytes())
                .map_err(|e| format!("cannot write {}: {e}", target.display()))?;
        }
        std::fs::write(staging.join(MANIFEST_JSON), manifest_text.as_bytes()).map_err(|e| {
            format!(
                "cannot write {}: {e}",
                staging.join(MANIFEST_JSON).display()
            )
        })?;
        std::fs::write(staging.join(PREVIEW_PNG), &preview)
            .map_err(|e| format!("cannot write {}: {e}", staging.join(PREVIEW_PNG).display()))?;
        Ok(())
    };
    if let Err(error) = write_staging() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(error);
    }
    // On Unix, rename replaces an existing empty folder in one atomic step.
    // Windows cannot rename a folder over an existing folder, so remove the
    // empty target first and recreate it if the rename fails.
    #[cfg(windows)]
    if existed && let Err(error) = std::fs::remove_dir(path) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(format!("cannot write {}: {error}", path.display()));
    }
    if let Err(error) = std::fs::rename(&staging, path) {
        let _ = std::fs::remove_dir_all(&staging);
        #[cfg(windows)]
        if existed {
            let _ = std::fs::create_dir(path);
        }
        return Err(format!("cannot write {}: {error}", path.display()));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::{ShapeInput, VectorPaint};

    #[test]
    fn numbers_and_colors_use_the_contract_format() {
        assert_eq!(fmt_number(0.0), "0");
        assert_eq!(fmt_number(-0.0), "0");
        assert_eq!(fmt_number(1.0), "1");
        assert_eq!(fmt_number(0.1234567), "0.123457");
        assert_eq!(fmt_degrees(0.4), "22.9183");
        assert_eq!(fmt_degrees(-0.25), "-14.3239");
        assert_eq!(scalar_color(0.25), "rgb(25%, 25%, 25%)");
        assert_eq!(scalar_color(0.0), "rgb(0%, 0%, 0%)");
        assert_eq!(scalar_color(1.0), "rgb(100%, 100%, 100%)");
        assert_eq!(color_text([0xe8, 0xc5, 0x47]), "#e8c547");
    }

    #[test]
    fn layer_svg_writes_shapes_and_gradients_without_strokes() {
        let mut vector = VectorPaint::new();
        let input: ShapeInput = ShapeInput::from_json(
            &json!({
                "kind": "circle",
                "center": [0.5, 0.5],
                "radius": 0.2,
                "fill": {"type": "solid", "color": "#e8c547"},
                "opacity": 0.8
            }),
            Channel::Base,
        )
        .expect("circle");
        vector.add_shapes(Channel::Base, 0, &[input]).expect("add");
        let shape = &vector.shapes(Channel::Base, 0).unwrap()[0];
        let svg = layer_svg(std::slice::from_ref(shape));
        assert!(svg.contains("viewBox=\"0 0 1 1\""), "{svg}");
        assert!(
            svg.contains(
                "<circle cx=\"0.5\" cy=\"0.5\" r=\"0.2\" fill=\"#e8c547\" fill-opacity=\"0.8\"/>"
            ),
            "{svg}"
        );
        assert!(!svg.contains("stroke"), "{svg}");

        let gradient: ShapeInput = ShapeInput::from_json(
            &json!({
                "kind": "rect",
                "center": [0.5, 0.5],
                "half_size": [0.2, 0.1],
                "rotation": 0.0,
                "fill": {
                    "type": "linear",
                    "from": [0.3, 0.5],
                    "to": [0.7, 0.5],
                    "stops": [
                        {"at": 0.0, "value": 0.0},
                        {"at": 1.0, "value": 0.5}
                    ]
                },
                "opacity": 1.0
            }),
            Channel::Roughness,
        )
        .expect("rect");
        vector
            .add_shapes(Channel::Roughness, 0, &[gradient])
            .expect("add");
        let shape = &vector.shapes(Channel::Roughness, 0).unwrap()[0];
        let svg = layer_svg(std::slice::from_ref(shape));
        assert!(svg.contains("gradientUnits=\"userSpaceOnUse\""), "{svg}");
        assert!(svg.contains("stop-color=\"rgb(0%, 0%, 0%)\""), "{svg}");
        assert!(svg.contains("stop-color=\"rgb(50%, 50%, 50%)\""), "{svg}");
        assert!(svg.contains("fill=\"url(#grad-"), "{svg}");
        assert!(svg.contains("transform=\"rotate(0 0.5 0.5)\""), "{svg}");
        assert!(
            svg.contains("x=\"0.3\" y=\"0.4\" width=\"0.4\" height=\"0.2\""),
            "{svg}"
        );
    }
}
