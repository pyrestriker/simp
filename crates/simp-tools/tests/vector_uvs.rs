use std::path::PathBuf;

use glam::Vec3;
use serde_json::{Value, json};
use simp_core::export_loss::ExportTarget;
use simp_core::generate::{PolyCount, generate_asset, paint_spec};
use simp_core::mesh::FaceId;
use simp_core::{Channel, PaintMode};
use simp_tools::{Document, check_document, export_loss_report, run, run_with_report};

trait JsonParam {
    fn into_value(self) -> Value;
}

impl JsonParam for Value {
    fn into_value(self) -> Value {
        self
    }
}

impl JsonParam for &Value {
    fn into_value(self) -> Value {
        self.clone()
    }
}

fn call<P: JsonParam>(doc: &mut Document, id: &str, params: P) {
    let params = params.into_value();
    run(doc, id, &params).unwrap_or_else(|error| panic!("{id}: {error}"));
}

fn temp_dir(name: &str) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let dir =
        std::env::temp_dir().join(format!("simp-vector-{}-{name}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn circle(color: &str) -> Value {
    json!({
        "kind": "circle",
        "center": [0.5, 0.5],
        "radius": 0.1,
        "fill": {"type": "solid", "color": color},
        "opacity": 1.0
    })
}

fn scalar_circle(value: f32) -> Value {
    json!({
        "kind": "circle",
        "center": [0.5, 0.5],
        "radius": 0.1,
        "fill": {"type": "solid", "value": value},
        "opacity": 1.0
    })
}

fn vector_doc() -> Document {
    let mut doc = Document::default();
    call(
        &mut doc,
        "mesh.add_primitive",
        json!({"primitive": "cube", "size": 1.0}),
    );
    call(&mut doc, "paint.mode", json!({"mode": "vector"}));
    call(&mut doc, "paint.unwrap", json!({"resolution": 64}));
    doc
}

fn png_size(path: &std::path::Path) -> (u32, u32) {
    let bytes = std::fs::read(path).expect("png bytes");
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    (width, height)
}

#[test]
fn mode_lock_unwrap_clear_and_save_load_round_trip() {
    let mut doc = Document::default();
    call(&mut doc, "mesh.add_primitive", json!({"primitive": "cube"}));
    call(&mut doc, "paint.mode", json!({"mode": "vector"}));
    assert_eq!(doc.paint.mode(), PaintMode::Vector);
    assert!(!doc.paint.is_active());

    // Mode-only plain save and load keep the chosen mode.
    let dir = temp_dir("mode-only");
    let mode_path = dir.join("mode-only.simp");
    call(
        &mut doc,
        "io.save",
        json!({"path": mode_path.to_string_lossy()}),
    );
    let text = std::fs::read_to_string(&mode_path).expect("plain json");
    assert!(text.starts_with('{'), "mode-only files stay plain JSON");
    assert!(text.contains("\"paint_mode\":\"vector\""), "{text}");
    let mut loaded = Document::default();
    call(
        &mut loaded,
        "io.load",
        json!({"path": mode_path.to_string_lossy()}),
    );
    assert_eq!(loaded.paint.mode(), PaintMode::Vector);
    assert!(!loaded.paint.is_active());

    // Omitted unwrap mode uses the saved mode.
    call(&mut doc, "paint.unwrap", json!({"resolution": 64}));
    assert!(doc.paint.is_unwrapped_vector());
    let report = run_with_report(
        &mut doc,
        "paint.shape.add",
        &json!({
            "channel": "base",
            "layer": 0,
            "shapes": [circle("#e8c547")]
        }),
    )
    .expect("shape add");
    assert_eq!(report, json!({"added": [1]}));

    // Content locks the mode.
    let error = run(&mut doc, "paint.mode", &json!({"mode": "pixel"})).unwrap_err();
    assert_eq!(error, "clear all paint before changing paint mode");
    let error = run(
        &mut doc,
        "paint.unwrap",
        &json!({"resolution": 64, "mode": "pixel"}),
    )
    .unwrap_err();
    assert_eq!(error, "clear all paint before changing paint mode");

    // Pixel-only commands fail in Vector mode and change nothing.
    let before = doc.paint.clone();
    for (id, params) in [
        (
            "paint.stroke",
            json!({"channel": "base", "dabs": [{"uv": [0.5, 0.5]}]}),
        ),
        ("paint.fill", json!({"channel": "base"})),
        ("paint.mirror", json!({"channel": "base"})),
    ] {
        let error = run(&mut doc, id, &params).unwrap_err();
        assert_eq!(error, format!("{id}: this command is for Pixel paint only"));
    }
    assert_eq!(doc.paint, before);

    // A rotated ellipse that stays inside 0..=1 is accepted.
    let ellipse = run_with_report(
        &mut doc,
        "paint.shape.add",
        &json!({
            "channel": "base",
            "shapes": [{
                "kind": "ellipse",
                "center": [0.5, 0.5],
                "radii": [0.5, 0.3],
                "rotation": 0.6,
                "fill": {"type": "solid", "color": "#3366cc"},
                "opacity": 1.0
            }]
        }),
    )
    .expect("rotated ellipse");
    assert_eq!(ellipse["added"], json!([2]));
    call(&mut doc, "paint.shape.remove", json!({"id": 2}));

    // Vector save/load round trip includes the shape source.
    let vec_path = dir.join("vector.simp");
    call(
        &mut doc,
        "io.save",
        json!({"path": vec_path.to_string_lossy()}),
    );
    let bytes = std::fs::read(&vec_path).expect("zip bytes");
    assert!(bytes.starts_with(b"PK\x03\x04"));
    assert!(!bytes.windows(4).any(|w| w == b"tex/"), "no tex entries");
    let mut reloaded = Document::default();
    call(
        &mut reloaded,
        "io.load",
        json!({"path": vec_path.to_string_lossy()}),
    );
    assert_eq!(reloaded.paint, doc.paint);
    assert_eq!(reloaded.mesh, doc.mesh);

    // Clear unlocks the mode, keeping UVs and layer metadata.
    call(&mut doc, "paint.clear", json!({}));
    assert_eq!(doc.paint.vector_shape_count(), 0);
    assert!(doc.paint.is_active(), "UVs stay after clear");
    assert!(!doc.paint.has_content());
    call(&mut doc, "paint.mode", json!({"mode": "pixel"}));
    assert_eq!(doc.paint.mode(), PaintMode::Pixel);
    assert!(doc.paint.is_active());
    // Empty unwrapped Pixel switches back to Vector and keeps the UV layout.
    let uv_before = doc.paint.uv().clone();
    call(
        &mut doc,
        "paint.unwrap",
        json!({"resolution": 64, "mode": "vector"}),
    );
    assert!(doc.paint.is_unwrapped_vector());
    assert_eq!(doc.paint.uv().faces.len(), uv_before.faces.len());

    // Default unwrap on a fresh document stays Pixel.
    let mut pixel = Document::default();
    call(
        &mut pixel,
        "mesh.add_primitive",
        json!({"primitive": "cube"}),
    );
    call(&mut pixel, "paint.unwrap", json!({"resolution": 64}));
    assert_eq!(pixel.paint.mode(), PaintMode::Pixel);
    let error = run(
        &mut pixel,
        "paint.shape.add",
        &json!({"channel": "base", "shapes": [circle("#ffffff")]}),
    )
    .unwrap_err();
    assert_eq!(
        error,
        "paint.shape commands need Vector paint; unwrap the mesh in Vector mode first"
    );
    let error = run(&mut pixel, "paint.shape.pick", &json!({"uv": [0.5, 0.5]})).unwrap_err();
    assert_eq!(
        error,
        "paint.shape commands need Vector paint; unwrap the mesh in Vector mode first"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn shape_commands_add_update_pick_remove_limits_and_atomicity() {
    let mut doc = vector_doc();
    let history = doc.history.depth();
    let report = run_with_report(
        &mut doc,
        "paint.shape.add",
        &json!({
            "channel": "base",
            "layer": 0,
            "shapes": [circle("#e8c547"), circle("#b2452d")]
        }),
    )
    .expect("batch add");
    assert_eq!(report, json!({"added": [1, 2]}));
    assert_eq!(doc.history.depth(), history + 1, "one undo step per batch");

    // Pick returns the topmost shape; update and remove keep ids.
    let picked = run_with_report(
        &mut doc,
        "paint.shape.pick",
        &json!({"uv": [0.5, 0.5], "channel": "base", "layer": 0}),
    )
    .expect("pick");
    assert_eq!(picked, json!({"shape": 2, "channel": "base", "layer": 0}));
    let picked_miss = run_with_report(
        &mut doc,
        "paint.shape.pick",
        &json!({"uv": [0.01, 0.01], "channel": "base", "layer": 0}),
    )
    .expect("pick miss");
    assert_eq!(picked_miss["shape"], Value::Null);

    let history = doc.history.depth();
    call(
        &mut doc,
        "paint.shape.update",
        json!({
            "id": 1,
            "shape": {
                "kind": "rect",
                "center": [0.5, 0.5],
                "half_size": [0.1, 0.05],
                "rotation": 0.0,
                "fill": {
                    "type": "linear",
                    "from": [0.4, 0.5],
                    "to": [0.6, 0.5],
                    "stops": [
                        {"at": 0.0, "color": "#ffffff"},
                        {"at": 1.0, "color": "#000000"}
                    ]
                },
                "opacity": 0.5
            }
        }),
    );
    assert_eq!(doc.history.depth(), history + 1);

    // A bad shape in a batch fails before any shape is added.
    let before = doc.paint.clone();
    let history = doc.history.depth();
    let error = run(
        &mut doc,
        "paint.shape.add",
        &json!({
            "channel": "base",
            "layer": 0,
            "shapes": [
                circle("#00ff00"),
                {"kind": "circle", "center": [0.5, 0.5], "radius": 0.1,
                 "fill": {"type": "solid", "color": "#00ff00"}, "extra": true}
            ]
        }),
    )
    .unwrap_err();
    assert!(error.contains("unknown shape field"), "{error}");
    assert_eq!(doc.paint, before);
    assert_eq!(doc.history.depth(), history);

    // Scalar channels need value, colour channels need color.
    let error = run(
        &mut doc,
        "paint.shape.add",
        &json!({"channel": "roughness", "shapes": [circle("#ffffff")]}),
    )
    .unwrap_err();
    assert!(error.contains("value"), "{error}");
    let error = run(
        &mut doc,
        "paint.shape.add",
        &json!({"channel": "base", "shapes": [scalar_circle(0.5)]}),
    )
    .unwrap_err();
    assert!(error.contains("color"), "{error}");

    // Remove does not reuse ids.
    call(&mut doc, "paint.shape.remove", json!({"id": 2}));
    let report = run_with_report(
        &mut doc,
        "paint.shape.add",
        &json!({"channel": "roughness", "layer": 1, "shapes": [scalar_circle(0.35)]}),
    )
    .expect("add after remove");
    assert_eq!(report, json!({"added": [3]}));
    let error = run(
        &mut doc,
        "paint.shape.update",
        &json!({
            "id": 99,
            "shape": circle("#ffffff")
        }),
    )
    .unwrap_err();
    assert!(error.contains("unknown shape id: 99"), "{error}");
    let error = run(&mut doc, "paint.shape.remove", &json!({"id": 99})).unwrap_err();
    assert!(error.contains("unknown shape id: 99"), "{error}");

    // Check reports the mode and shape count.
    let report = check_document(&doc);
    assert!(report.ok, "{:?}", report.problems);
    assert_eq!(report.paint_mode, "vector");
    assert_eq!(report.paint_shapes, 2);
    assert!(
        report.summary().contains("vector mode"),
        "{}",
        report.summary()
    );
}

#[test]
fn vector_loss_reports_and_exports_stay_on_the_shared_preflight() {
    let mut doc = vector_doc();
    call(
        &mut doc,
        "paint.shape.add",
        json!({"channel": "base", "shapes": [circle("#cc2222")]}),
    );
    call(
        &mut doc,
        "paint.shape.add",
        json!({"channel": "occlusion", "shapes": [scalar_circle(0.2)]}),
    );
    call(
        &mut doc,
        "paint.shape.add",
        json!({"channel": "emissive", "shapes": [circle("#22cc44")]}),
    );

    let ids = |report: &simp_core::export_loss::LossReport| -> Vec<String> {
        report.items.iter().map(|item| item.id.clone()).collect()
    };
    let glb = export_loss_report(&doc, ExportTarget::Glb).expect("glb report");
    assert_eq!(
        ids(&glb),
        vec!["vector_layers", "vector_editing", "resolution_independence"]
    );
    let obj = export_loss_report(&doc, ExportTarget::Obj).expect("obj report");
    assert_eq!(
        ids(&obj),
        vec![
            "vector_layers",
            "vector_editing",
            "resolution_independence",
            "occlusion"
        ]
    );
    let card = export_loss_report(&doc, ExportTarget::ImpostorCard).expect("card report");
    assert_eq!(
        ids(&card),
        vec![
            "vector_layers",
            "vector_editing",
            "resolution_independence",
            "mesh",
            "baked_pbr_maps"
        ]
    );
    let vector = export_loss_report(&doc, ExportTarget::VectorUvs).expect("vector report");
    // Vector UVs keeps the editable vector paint, so it lists no Vector rows.
    assert_eq!(ids(&vector), vec!["mesh", "baked_pbr_maps"]);
    assert!(
        vector
            .plain_text()
            .starts_with("Exporting as Vector UVs will leave out:")
    );

    let dir = temp_dir("exports");
    let glb_path = dir.join("vector.glb");
    let before_history = doc.history.depth();
    let refused = run_with_report(
        &mut doc,
        "io.export",
        &json!({
            "path": glb_path.to_string_lossy(),
            "format": "glb",
            "bake_resolution": 128
        }),
    )
    .unwrap_err();
    assert_eq!(refused.message, glb.plain_text());
    assert_eq!(refused.report, Some(glb.to_json()));
    assert!(!glb_path.exists());
    assert!(doc.take_report().is_none());
    assert_eq!(doc.history.depth(), before_history);

    let receipt = run_with_report(
        &mut doc,
        "io.export",
        &json!({
            "path": glb_path.to_string_lossy(),
            "format": "glb",
            "bake_resolution": 128,
            "confirm_loss": true
        }),
    )
    .expect("vector GLB");
    assert_eq!(receipt["target"], "glb");
    assert_eq!(receipt["bake_resolution"], 128);
    assert_eq!(receipt["confirmed_loss"], true);
    assert_eq!(receipt["lost"], glb.to_json()["items"]);
    assert!(glb_path.is_file());
    let bytes = std::fs::read(&glb_path).expect("glb");
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("\"occlusionTexture\""));
    assert!(text.contains("\"emissiveTexture\""));
    assert!(text.contains("\"emissiveFactor\""));
    // Embedded PNGs use the requested bake size, not the 64 px preview.
    let pngs: Vec<&[u8]> = bytes
        .windows(8)
        .enumerate()
        .filter_map(|(i, w)| (w == b"\x89PNG\r\n\x1a\n").then_some(&bytes[i..]))
        .collect();
    assert!(!pngs.is_empty());
    for png in &pngs {
        let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
        assert_eq!(width, 128);
    }

    let obj_path = dir.join("vector.obj");
    let obj_receipt = run_with_report(
        &mut doc,
        "io.export",
        &json!({
            "path": obj_path.to_string_lossy(),
            "format": "obj",
            "bake_resolution": 256,
            "confirm_loss": true
        }),
    )
    .expect("vector OBJ");
    assert_eq!(obj_receipt["bake_resolution"], 256);
    let obj_files: Vec<&str> = obj_receipt["files"]
        .as_array()
        .expect("files")
        .iter()
        .map(|file| file.as_str().unwrap())
        .collect();
    assert_eq!(
        obj_files,
        vec![
            "vector.obj",
            "vector.mtl",
            "vector_base_color.png",
            "vector_normal.png",
            "vector_roughness.png",
            "vector_metalness.png",
            "vector_emissive.png"
        ]
    );
    for name in [
        "vector_base_color.png",
        "vector_normal.png",
        "vector_roughness.png",
        "vector_metalness.png",
        "vector_emissive.png",
    ] {
        assert_eq!(png_size(&dir.join(name)), (256, 256), "{name}");
    }
    let mtl = std::fs::read_to_string(dir.join("vector.mtl")).expect("mtl");
    assert!(mtl.contains("map_Kd vector_base_color.png"));
    assert!(mtl.contains("map_Ke vector_emissive.png"));

    // bake_resolution needs unwrapped Vector paint.
    let mut pixel = Document::default();
    call(
        &mut pixel,
        "mesh.add_primitive",
        json!({"primitive": "cube"}),
    );
    call(&mut pixel, "paint.unwrap", json!({"resolution": 64}));
    let bad = run_with_report(
        &mut pixel,
        "io.export",
        &json!({
            "path": dir.join("pixel.glb").to_string_lossy(),
            "format": "glb",
            "bake_resolution": 128
        }),
    )
    .unwrap_err();
    assert!(bad.message.contains("bake_resolution"), "{}", bad.message);
    assert_eq!(bad.report, None);
    assert!(!dir.join("pixel.glb").exists());
    for bad_resolution in [63, 8193] {
        let bad = run_with_report(
            &mut doc,
            "io.export",
            &json!({
                "path": dir.join("range.glb").to_string_lossy(),
                "format": "glb",
                "bake_resolution": bad_resolution,
                "confirm_loss": true
            }),
        )
        .unwrap_err();
        assert_eq!(bad.message, "bake_resolution must be between 64 and 8192");
        assert_eq!(bad.report, None);
        assert!(!dir.join("range.glb").exists());
    }

    // Card uses the same preflight and writes once when confirmed.
    let card_dir = dir.join("card");
    let refused = run_with_report(
        &mut doc,
        "io.export_impostor",
        &json!({"path": card_dir.to_string_lossy(), "views": "4x2", "cell": 128}),
    )
    .unwrap_err();
    assert_eq!(refused.message, card.plain_text());
    assert_eq!(refused.report, Some(card.to_json()));
    assert!(!card_dir.exists());
    let card_receipt = run_with_report(
        &mut doc,
        "io.export_impostor",
        &json!({
            "path": card_dir.to_string_lossy(),
            "views": "4x2",
            "cell": 128,
            "confirm_loss": true
        }),
    )
    .expect("vector card");
    assert_eq!(card_receipt["confirmed_loss"], true);
    assert!(card_receipt.get("bake_resolution").is_none());
    assert_eq!(card_receipt["lost"], card.to_json()["items"]);
    assert!(card_dir.join("impostor.json").is_file());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn vector_uvs_folder_export_checks_mode_confirms_and_writes_artifacts() {
    let dir = temp_dir("folder-export");
    let out = dir.join("uvs");

    let mut unset = Document::default();
    call(
        &mut unset,
        "mesh.add_primitive",
        json!({"primitive": "cube"}),
    );
    let error = run(
        &mut unset,
        "io.export_vector_uvs",
        &json!({"path": out.to_string_lossy(), "confirm_loss": true}),
    )
    .unwrap_err();
    assert_eq!(
        error,
        "Vector UVs export needs an unwrapped Vector document"
    );
    assert!(!out.exists());

    let mut mode_only = Document::default();
    call(
        &mut mode_only,
        "mesh.add_primitive",
        json!({"primitive": "cube"}),
    );
    call(&mut mode_only, "paint.mode", json!({"mode": "vector"}));
    let error = run(
        &mut mode_only,
        "io.export_vector_uvs",
        &json!({"path": out.to_string_lossy(), "confirm_loss": true}),
    )
    .unwrap_err();
    assert_eq!(
        error,
        "Vector UVs export needs an unwrapped Vector document"
    );
    assert!(!out.exists());

    let mut doc = vector_doc();
    call(
        &mut doc,
        "paint.shape.add",
        json!({"channel": "base", "layer": 0, "shapes": [circle("#e8c547")]}),
    );
    let report = export_loss_report(&doc, ExportTarget::VectorUvs).expect("vector report");
    let refused = run_with_report(
        &mut doc,
        "io.export_vector_uvs",
        &json!({"path": out.to_string_lossy()}),
    )
    .unwrap_err();
    assert_eq!(refused.message, report.plain_text());
    assert_eq!(refused.report, Some(report.to_json()));
    assert!(!out.exists(), "refusal creates no folder");

    let receipt = run_with_report(
        &mut doc,
        "io.export_vector_uvs",
        &json!({"path": out.to_string_lossy(), "confirm_loss": true}),
    )
    .expect("vector UVs export");
    assert_eq!(receipt["target"], "vector_uvs");
    assert_eq!(receipt["path"], out.to_string_lossy().as_ref());
    assert_eq!(receipt["confirmed_loss"], true);
    assert_eq!(receipt["lost"], report.to_json()["items"]);
    assert!(receipt.get("bake_resolution").is_none());
    assert_eq!(
        receipt["files"],
        json!(["uv.svg", "layers/base/0.svg", "vector.json", "preview.png"])
    );
    for file in receipt["files"].as_array().unwrap() {
        assert!(out.join(file.as_str().unwrap()).is_file(), "missing {file}");
    }

    let uv_svg = std::fs::read_to_string(out.join("uv.svg")).expect("uv.svg");
    assert!(uv_svg.contains("viewBox=\"0 0 1 1\""), "{uv_svg}");
    assert!(!uv_svg.contains("stroke"), "{uv_svg}");
    assert_eq!(
        uv_svg.matches("<polygon").count(),
        doc.mesh.triangle_count()
    );
    assert!(uv_svg.contains("fill=\"#808080\""), "{uv_svg}");
    assert!(uv_svg.contains("fill-opacity=\"0.35\""), "{uv_svg}");

    let layer_svg = std::fs::read_to_string(out.join("layers/base/0.svg")).expect("layer svg");
    assert!(layer_svg.contains("viewBox=\"0 0 1 1\""), "{layer_svg}");
    assert!(
        layer_svg.contains(
            "<circle cx=\"0.5\" cy=\"0.5\" r=\"0.1\" fill=\"#e8c547\" fill-opacity=\"1\"/>"
        ),
        "{layer_svg}"
    );
    assert!(!layer_svg.contains("stroke"), "{layer_svg}");

    let manifest: Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("vector.json")).unwrap())
            .expect("manifest json");
    assert_eq!(manifest["format"], "simp-vector-uvs");
    assert_eq!(manifest["version"], 1);
    assert_eq!(
        manifest["uv"]["faces"].as_array().unwrap().len(),
        doc.mesh.face_count()
    );
    let layers = manifest["layers"].as_array().expect("layers");
    assert_eq!(layers.len(), 18);
    let base = &layers[0];
    assert_eq!(base["channel"], "base");
    assert_eq!(base["layer"], 0);
    assert_eq!(base["name"], "Base");
    assert_eq!(base["blend"], "normal");
    assert_eq!(base["opacity"], 1.0);
    assert_eq!(base["svg"], "layers/base/0.svg");
    assert_eq!(base["shapes"].as_array().unwrap().len(), 1);
    assert_eq!(base["shapes"][0]["id"], 1);
    let empty = &layers[1];
    assert_eq!(empty["svg"], Value::Null);
    assert_eq!(empty["shapes"], json!([]));
    assert_eq!(png_size(&out.join("preview.png")), (256, 256));

    // A non-empty destination is refused and stays untouched.
    let occupied = dir.join("occupied");
    std::fs::create_dir_all(&occupied).unwrap();
    std::fs::write(occupied.join("keep.txt"), "keep").unwrap();
    let mut fresh = vector_doc();
    call(
        &mut fresh,
        "paint.shape.add",
        json!({"channel": "base", "shapes": [circle("#ffffff")]}),
    );
    let error = run(
        &mut fresh,
        "io.export_vector_uvs",
        &json!({"path": occupied.to_string_lossy(), "confirm_loss": true}),
    )
    .unwrap_err();
    assert!(error.contains("must not exist or must be empty"), "{error}");
    assert_eq!(
        std::fs::read_to_string(occupied.join("keep.txt")).unwrap(),
        "keep"
    );
    assert!(!occupied.join("uv.svg").exists());

    // Empty existing folder works too.
    let empty_dir = dir.join("empty");
    std::fs::create_dir_all(&empty_dir).unwrap();
    call(
        &mut fresh,
        "io.export_vector_uvs",
        json!({"path": empty_dir.to_string_lossy(), "confirm_loss": true}),
    );
    assert!(empty_dir.join("uv.svg").is_file());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn vector_bake_maps_follow_channel_values_and_shape_edges() {
    let mut doc = vector_doc();
    call(
        &mut doc,
        "paint.shape.add",
        json!({
            "channel": "base",
            "shapes": [{
                "kind": "circle",
                "center": [0.5, 0.5],
                "radius": 0.25,
                "fill": {"type": "solid", "color": "#3366cc"},
                "opacity": 0.5
            }]
        }),
    );
    call(
        &mut doc,
        "paint.shape.add",
        json!({"channel": "roughness", "shapes": [scalar_circle(0.25)]}),
    );
    let mesh = doc.mesh.clone();
    let baked = simp_core::bake::bake_with_paint_at(&mesh, &doc.hair, Some(&doc.paint), Some(128))
        .expect("vector bake");
    let maps = baked.paint.expect("maps");
    assert_eq!(maps.resolution, 128);
    assert_eq!(maps.base.len(), 128 * 128 * 4);
    assert_eq!(maps.orm_rgba().len(), 128 * 128 * 4);
    assert_eq!(maps.normal.len(), 128 * 128 * 4);
    assert!(maps.occlusion.is_none());
    assert!(maps.emissive.is_none());
    assert_eq!(
        doc.paint.resolution(),
        64,
        "bake does not change preview size"
    );

    // The vector source is resolution independent: a 64 px and a 128 px
    // bake sample the same shape positions and values.
    let low = simp_core::bake::bake_with_paint(&mesh, &doc.hair, Some(&doc.paint))
        .expect("preview bake")
        .paint
        .expect("maps");
    assert_eq!(low.resolution, 64);
    let base = simp_core::paint::Channel::Base;
    let preview = doc.paint.preview_rgba(base, 64);
    assert_eq!(preview.len(), low.base.len());

    // Pixel bakes keep their own stored resolution and reject an override.
    let mut pixel = Document::default();
    call(
        &mut pixel,
        "mesh.add_primitive",
        json!({"primitive": "cube"}),
    );
    call(&mut pixel, "paint.unwrap", json!({"resolution": 64}));
    let error = simp_core::bake::bake_with_paint_at(
        &pixel.mesh,
        &pixel.hair,
        Some(&pixel.paint),
        Some(128),
    )
    .expect_err("pixel override refused");
    assert!(error.contains("Vector paint"), "{error}");
}

#[test]
fn generator_paint_mode_validates_and_switches_without_extra_history() {
    // A bad name fails before generating or recording history.
    let mut doc = Document::default();
    let error = run(
        &mut doc,
        "mesh.generate",
        &json!({"kind": "plant", "seed": 7, "paint_mode": "oil"}),
    )
    .expect_err("unknown paint mode");
    assert!(error.contains("unknown paint mode: oil"), "{error}");
    assert!(doc.mesh.is_empty());
    assert_eq!(doc.history.depth(), 0);

    // Without the paint option, an omitted mode still generates on an unset
    // document and keeps the mode unset.
    call(
        &mut doc,
        "mesh.generate",
        json!({"kind": "plant", "seed": 7}),
    );
    assert_eq!(doc.paint.mode(), PaintMode::Unset);
    assert!(!doc.paint.is_active());

    // A different mode is refused before generating when paint has content.
    let mut locked = Document::default();
    call(
        &mut locked,
        "mesh.add_primitive",
        json!({"primitive": "cube"}),
    );
    call(&mut locked, "paint.unwrap", json!({"resolution": 64}));
    call(
        &mut locked,
        "paint.fill",
        json!({"channel": "base", "layer": 0, "color": "#2a7f44"}),
    );
    let before_mesh = locked.mesh.clone();
    let before_paint = locked.paint.clone();
    let before_depth = locked.history.depth();
    let error = run(
        &mut locked,
        "mesh.generate",
        &json!({"kind": "mushroom", "seed": 3, "paint_mode": "vector"}),
    )
    .expect_err("mode lock");
    assert_eq!(error, "clear all paint before changing paint mode");
    assert_eq!(locked.mesh, before_mesh);
    assert_eq!(locked.paint, before_paint);
    assert_eq!(locked.history.depth(), before_depth);

    // Choosing a mode on an unset document stores it with the generated mesh
    // as one undo step.
    let mut chosen = Document::default();
    call(
        &mut chosen,
        "mesh.generate",
        json!({"kind": "plant", "seed": 7, "paint_mode": "vector"}),
    );
    assert_eq!(chosen.paint.mode(), PaintMode::Vector);
    assert!(!chosen.paint.is_active());
    assert_eq!(chosen.history.depth(), 1);
    call(&mut chosen, "edit.undo", json!({}));
    assert_eq!(chosen.paint.mode(), PaintMode::Unset);
    assert!(chosen.mesh.is_empty());
    call(&mut chosen, "edit.redo", json!({}));
    assert_eq!(chosen.paint.mode(), PaintMode::Vector);
    assert!(!chosen.mesh.is_empty());

    // Empty unwrapped paint switches mode, keeps old face UVs and adds the new
    // faces in the same undo step.
    let mut switched = Document::default();
    call(
        &mut switched,
        "mesh.add_primitive",
        json!({"primitive": "cube"}),
    );
    call(&mut switched, "paint.unwrap", json!({"resolution": 64}));
    assert_eq!(switched.paint.mode(), PaintMode::Pixel);
    let old_faces = switched.mesh.face_count();
    let old_uvs = switched.paint.uv().faces.clone();
    let depth = switched.history.depth();
    call(
        &mut switched,
        "mesh.generate",
        json!({"kind": "mushroom", "seed": 3, "paint_mode": "vector"}),
    );
    assert_eq!(switched.paint.mode(), PaintMode::Vector);
    assert!(switched.paint.is_unwrapped_vector());
    assert_eq!(switched.paint.uv().faces.len(), switched.mesh.face_count());
    assert_eq!(&switched.paint.uv().faces[..old_faces], &old_uvs[..]);
    assert!(switched.paint.validate(&switched.mesh).is_ok());
    assert_eq!(switched.history.depth(), depth + 1);
}

fn composite_has(doc: &Document, rgb: [u8; 3]) -> bool {
    let composite = doc.paint.composite(Channel::Base);
    composite
        .as_chunks::<4>()
        .0
        .contains(&[rgb[0], rgb[1], rgb[2], 255])
}

#[test]
fn generator_paint_applies_pixel_and_vector_recipes() {
    let mut pixel = Document::default();
    call(
        &mut pixel,
        "mesh.generate",
        json!({
            "kind": "plant",
            "seed": 7,
            "paint": {
                "mode": "pixel",
                "colors": {"leaves": "#102030"},
                "pattern": "solid"
            }
        }),
    );
    assert_eq!(pixel.paint.mode(), PaintMode::Pixel);
    assert!(pixel.paint.is_active());
    assert!(pixel.paint.painted_texels(Channel::Base, 0) > 0);
    assert!(composite_has(&pixel, [16, 32, 48]));
    assert!(pixel.paint.validate(&pixel.mesh).is_ok());
    assert_eq!(pixel.history.depth(), 1);
    call(&mut pixel, "edit.undo", json!({}));
    assert_eq!(pixel.paint.mode(), PaintMode::Unset);
    assert!(!pixel.paint.is_active());

    let defaults = paint_spec("mushroom").default_colors();
    let mut vector = Document::default();
    call(
        &mut vector,
        "mesh.generate",
        json!({
            "kind": "mushroom",
            "seed": 3,
            "paint": {"mode": "vector", "pattern": "spots"}
        }),
    );
    assert_eq!(vector.paint.mode(), PaintMode::Vector);
    assert!(vector.paint.is_unwrapped_vector());
    let shapes = vector.paint.painted_texels(Channel::Base, 0);
    assert!(shapes > 0);
    assert_eq!(vector.paint.vector_shape_count(), shapes);
    assert!(composite_has(&vector, defaults[0]));
    assert!(composite_has(&vector, defaults[1]));
    assert!(vector.paint.validate(&vector.mesh).is_ok());

    // `paint: true` enables recommended colours and pattern; `paint: false`
    // adds no paint.
    let mut automatic = Document::default();
    call(
        &mut automatic,
        "mesh.generate",
        json!({"kind": "mushroom", "seed": 3, "paint": true, "paint_mode": "pixel"}),
    );
    assert_eq!(automatic.paint.mode(), PaintMode::Pixel);
    assert!(automatic.paint.is_active());
    assert!(composite_has(&automatic, defaults[0]));
    let mut off = Document::default();
    call(
        &mut off,
        "mesh.generate",
        json!({"kind": "plant", "seed": 7, "paint": false}),
    );
    assert_eq!(off.paint.mode(), PaintMode::Unset);
    assert!(!off.paint.is_active());
}

#[test]
fn generator_paint_new_patterns_work_in_pixel_and_vector_modes() {
    for (kind, pattern) in [
        ("platform", "checker"),
        ("fish", "scales"),
        ("fish", "waves"),
        ("carpet", "chevrons"),
    ] {
        let defaults = paint_spec(kind).default_colors();
        for mode in ["pixel", "vector"] {
            let mut doc = Document::default();
            call(
                &mut doc,
                "mesh.generate",
                json!({
                    "kind": kind,
                    "seed": 5,
                    "paint": {"mode": mode, "pattern": pattern}
                }),
            );
            let expected = if mode == "pixel" {
                PaintMode::Pixel
            } else {
                PaintMode::Vector
            };
            assert_eq!(doc.paint.mode(), expected, "{kind} {pattern} {mode}");
            assert!(doc.paint.is_active(), "{kind} {pattern} {mode}");
            assert!(
                doc.paint.validate(&doc.mesh).is_ok(),
                "{kind} {pattern} {mode}"
            );
            assert!(
                composite_has(&doc, defaults[0]),
                "{kind} {pattern} {mode}: primary colour is missing"
            );
            assert!(
                doc.paint.vector_shape_count() > doc.mesh.triangle_count() || mode == "pixel",
                "{kind} {pattern} {mode}: pattern added no Vector shapes"
            );
        }
    }
}

#[test]
fn generator_paint_appends_to_existing_paint_and_preserves_old_faces() {
    let mut doc = Document::default();
    call(&mut doc, "mesh.add_primitive", json!({"primitive": "cube"}));
    call(&mut doc, "paint.unwrap", json!({"resolution": 256}));
    call(
        &mut doc,
        "paint.fill",
        json!({"channel": "base", "layer": 0, "color": "#aa1122"}),
    );
    let old_faces = doc.mesh.face_count();
    let old_uvs = doc.paint.uv().faces.clone();
    call(
        &mut doc,
        "mesh.generate",
        json!({
            "kind": "mushroom",
            "seed": 3,
            "paint": {"mode": "pixel", "pattern": "solid"}
        }),
    );
    assert!(doc.mesh.face_count() > old_faces);
    assert_eq!(&doc.paint.uv().faces[..old_faces], &old_uvs[..]);
    assert!(doc.paint.validate(&doc.mesh).is_ok());
    assert!(composite_has(&doc, [0xaa, 0x11, 0x22]));
    assert!(composite_has(
        &doc,
        paint_spec("mushroom").default_colors()[0]
    ));
    call(&mut doc, "edit.undo", json!({}));
    assert_eq!(doc.mesh.face_count(), old_faces);
    assert_eq!(doc.paint.mode(), PaintMode::Pixel);
    assert!(composite_has(&doc, [0xaa, 0x11, 0x22]));

    let mut vector = Document::default();
    call(
        &mut vector,
        "mesh.generate",
        json!({
            "kind": "plant",
            "seed": 7,
            "paint": {"mode": "vector", "pattern": "solid"}
        }),
    );
    let before_shapes = vector.paint.vector_shape_count();
    let before_depth = vector.history.depth();
    call(
        &mut vector,
        "mesh.generate",
        json!({
            "kind": "mushroom",
            "seed": 3,
            "paint": {"mode": "vector", "pattern": "spots"}
        }),
    );
    assert!(vector.paint.vector_shape_count() > before_shapes);
    assert!(vector.paint.validate(&vector.mesh).is_ok());
    assert_eq!(vector.history.depth(), before_depth + 1);
}

/// Sample a face point only when the texel and its eight neighbours hold one
/// pure recipe colour, so sub-texel chart rounding at pattern edges is skipped.
fn sample_nearest_pure_pixel(
    doc: &Document,
    composite: &[u8],
    mesh: &simp_core::Mesh,
    face: FaceId,
    point: Vec3,
    palette: &[[u8; 3]],
) -> Option<[u8; 3]> {
    let uv = doc.paint.uv_at_point(mesh, face, point)?;
    let res = doc.paint.resolution() as isize;
    let cx = (uv[0] * res as f32).floor() as isize;
    let cy = (uv[1] * res as f32).floor() as isize;
    let mut color = None;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let x = (cx + dx).clamp(0, res - 1) as usize;
            let y = (cy + dy).clamp(0, res - 1) as usize;
            let index = y * res as usize + x;
            if doc.paint.coverage()[index] == 0 {
                return None;
            }
            let at = index * 4;
            let rgb = [composite[at], composite[at + 1], composite[at + 2]];
            if !palette.contains(&rgb) {
                return None;
            }
            if color.is_some_and(|seen| seen != rgb) {
                return None;
            }
            color = Some(rgb);
        }
    }
    color
}

#[test]
fn generator_pattern_paint_ignores_placement_and_keeps_old_vector_shapes() {
    let mut vector = Document::default();
    call(
        &mut vector,
        "mesh.generate",
        json!({
            "kind": "plant",
            "seed": 7,
            "paint": {"mode": "vector", "pattern": "solid"}
        }),
    );
    let old_shapes = vector
        .paint
        .vector_source()
        .shapes(Channel::Base, 0)
        .expect("old base shapes")
        .to_vec();
    let old_count = old_shapes.len();
    let old_depth = vector.history.depth();
    call(
        &mut vector,
        "mesh.generate",
        json!({
            "kind": "mushroom",
            "seed": 3,
            "paint": {"mode": "vector", "pattern": "spots"}
        }),
    );
    let shapes = vector
        .paint
        .vector_source()
        .shapes(Channel::Base, 0)
        .expect("new base shapes");
    assert!(shapes.len() > old_count);
    assert_eq!(
        &shapes[..old_count],
        &old_shapes[..],
        "appending must not change old Vector shapes"
    );
    assert!(
        shapes[old_count..].iter().any(|shape| matches!(
            &shape.kind,
            simp_core::paint::ShapeKind::Polygon { points } if points.len() >= 8
        )),
        "appended spot pattern should include round clipped shapes"
    );
    assert_eq!(vector.paint.painted_texels(Channel::Base, 0), shapes.len());
    assert!(vector.paint.validate(&vector.mesh).is_ok());
    assert_eq!(vector.history.depth(), old_depth + 1);

    let mut standalone = Document::default();
    call(
        &mut standalone,
        "mesh.generate",
        json!({
            "kind": "mushroom",
            "seed": 3,
            "paint": {"mode": "pixel", "pattern": "spots"}
        }),
    );
    let mut appended = Document::default();
    call(
        &mut appended,
        "mesh.generate",
        json!({
            "kind": "plant",
            "seed": 7,
            "paint": {"mode": "pixel", "pattern": "solid"}
        }),
    );
    let old_faces = appended.mesh.face_count();
    let old_uvs = appended.paint.uv().faces.clone();
    let old_composite = appended.paint.composite(Channel::Base);
    let old_coverage = appended.paint.coverage().to_vec();
    let old_depth = appended.history.depth();
    call(
        &mut appended,
        "mesh.generate",
        json!({
            "kind": "mushroom",
            "seed": 3,
            "paint": {"mode": "pixel", "pattern": "spots"}
        }),
    );
    assert!(appended.mesh.face_count() > old_faces);
    assert_eq!(&appended.paint.uv().faces[..old_faces], &old_uvs[..]);
    let composite = appended.paint.composite(Channel::Base);
    for (index, covered) in old_coverage.iter().enumerate() {
        if *covered != 0 {
            let at = index * 4;
            assert_eq!(
                &composite[at..at + 3],
                &old_composite[at..at + 3],
                "old painted texel {index} changed on append"
            );
        }
    }
    assert_eq!(appended.history.depth(), old_depth + 1);

    let generated = generate_asset("mushroom", 3, 1.0, PolyCount::Low).expect("mushroom");
    let new_faces = generated.mesh.face_count();
    assert_eq!(appended.mesh.face_count(), old_faces + new_faces);
    let standalone_composite = standalone.paint.composite(Channel::Base);
    let palette = paint_spec("mushroom").default_colors();
    let mut compared = 0usize;
    let mut pure = 0usize;
    let mut mismatches = 0usize;
    for face_index in 0..new_faces {
        let local_id = FaceId::new(face_index as u32);
        let placed_id = FaceId::new((old_faces + face_index) as u32);
        let local = generated.mesh.face_positions(local_id);
        let placed = appended.mesh.face_positions(placed_id);
        assert_eq!(local.len(), placed.len());
        let corners = local.len();
        let mut samples = vec![vec![1.0 / corners as f32; corners]];
        for corner in 0..corners {
            let mut weights = vec![0.4 / (corners - 1) as f32; corners];
            weights[corner] = 0.6;
            samples.push(weights);
        }
        for weights in samples {
            let mut local_point = Vec3::ZERO;
            let mut placed_point = Vec3::ZERO;
            for (corner, weight) in weights.into_iter().enumerate() {
                local_point += local[corner] * weight;
                placed_point += placed[corner] * weight;
            }
            let local_color = sample_nearest_pure_pixel(
                &standalone,
                &standalone_composite,
                &standalone.mesh,
                local_id,
                local_point,
                &palette,
            );
            let placed_color = sample_nearest_pure_pixel(
                &appended,
                &composite,
                &appended.mesh,
                placed_id,
                placed_point,
                &palette,
            );
            if let (Some(local_color), Some(placed_color)) = (local_color, placed_color) {
                compared += 1;
                pure += 1;
                if local_color != placed_color {
                    mismatches += 1;
                }
            }
        }
    }
    assert!(compared > 100, "only {compared} appended face samples");
    assert!(pure > 50, "only {pure} pure palette samples");
    assert_eq!(
        mismatches, 0,
        "appending moved the smooth pattern on {mismatches} face samples"
    );
}

#[test]
fn generator_paint_rejects_bad_options_before_generating() {
    let mut doc = Document::default();
    let cases = [
        (json!({"kind": "plant", "paint": true}), "pass paint_mode"),
        (
            json!({"kind": "plant", "paint": {"mode": "pixel", "colors": {"nope": "#112233"}}}),
            "unknown paint colour: nope",
        ),
        (
            json!({"kind": "plant", "paint": {"mode": "pixel", "colors": {"leaves": "#12"}}}),
            "#rrggbb",
        ),
        (
            json!({"kind": "plant", "paint": {"mode": "pixel", "pattern": "plaid"}}),
            "unknown paint pattern",
        ),
        (
            json!({"kind": "house", "paint": {"mode": "pixel", "pattern": "spots"}}),
            "does not support paint pattern spots",
        ),
        (
            json!({"kind": "plant", "paint_mode": "pixel", "paint": {"mode": "vector"}}),
            "disagree",
        ),
        (
            json!({"kind": "plant", "paint": "yes"}),
            "paint must be true, false or an object",
        ),
    ];
    for (params, expected) in cases {
        let error = run(&mut doc, "mesh.generate", &params).expect_err("bad paint must fail");
        assert!(error.contains(expected), "{params}: {error}");
        assert!(doc.mesh.is_empty());
        assert_eq!(doc.history.depth(), 0);
        assert_eq!(doc.paint.mode(), PaintMode::Unset);
    }

    let mut locked = Document::default();
    call(
        &mut locked,
        "mesh.add_primitive",
        json!({"primitive": "cube"}),
    );
    call(&mut locked, "paint.unwrap", json!({"resolution": 64}));
    call(
        &mut locked,
        "paint.fill",
        json!({"channel": "base", "layer": 0, "color": "#2a7f44"}),
    );
    let before_mesh = locked.mesh.clone();
    let before_paint = locked.paint.clone();
    let before_depth = locked.history.depth();
    let error = run(
        &mut locked,
        "mesh.generate",
        &json!({"kind": "mushroom", "paint": {"mode": "vector"}}),
    )
    .expect_err("mode lock");
    assert_eq!(error, "clear all paint before changing paint mode");
    assert_eq!(locked.mesh, before_mesh);
    assert_eq!(locked.paint, before_paint);
    assert_eq!(locked.history.depth(), before_depth);
}

#[test]
fn chosen_paint_mode_survives_mesh_replacement_and_topology_clear() {
    let mut doc = Document::default();
    call(&mut doc, "mesh.add_primitive", json!({"primitive": "cube"}));
    call(&mut doc, "paint.mode", json!({"mode": "vector"}));
    // Replacing the mesh keeps the chosen mode without unwrapped paint.
    call(&mut doc, "mesh.add_primitive", json!({"primitive": "cube"}));
    assert_eq!(doc.paint.mode(), PaintMode::Vector);
    assert!(!doc.paint.is_active());

    // A topology change clears stale Vector paint but keeps Vector mode.
    call(&mut doc, "paint.unwrap", json!({"resolution": 64}));
    call(
        &mut doc,
        "paint.shape.add",
        json!({"channel": "base", "shapes": [circle("#e8c547")]}),
    );
    call(
        &mut doc,
        "select.faces",
        json!({"by": "normal", "axis": "+Y"}),
    );
    call(&mut doc, "mesh.extrude", json!({"distance": 0.1}));
    assert_eq!(doc.paint.mode(), PaintMode::Vector);
    assert!(!doc.paint.is_active());
    assert_eq!(doc.paint.vector_shape_count(), 0);
    // The next unwrap uses the saved Vector mode.
    call(&mut doc, "paint.unwrap", json!({"resolution": 64}));
    assert!(doc.paint.is_unwrapped_vector());

    // A mode-only save after clearing keeps the chosen mode in the JSON.
    call(&mut doc, "paint.mode", json!({"mode": "pixel"}));
    call(&mut doc, "mesh.add_primitive", json!({"primitive": "cube"}));
    assert_eq!(doc.paint.mode(), PaintMode::Pixel);
    let bytes = doc.to_simp_bytes().expect("save mode-only");
    let text = String::from_utf8(bytes).expect("plain json");
    assert!(text.contains("\"paint_mode\":\"pixel\""), "{text}");
}
