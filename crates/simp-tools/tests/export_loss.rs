use std::path::PathBuf;

use serde_json::{Value, json};
use simp_core::export_loss::ExportTarget;
use simp_core::{Channel, MESH_BASE_COLOR, linear_to_srgb};
use simp_tools::{
    Document, export_loss_report, run, run_json_with_report, run_script, run_script_with_reports,
    run_with_report,
};

fn call(doc: &mut Document, id: &str, params: Value) {
    run(doc, id, &params).unwrap_or_else(|error| panic!("{id}: {error}"));
}

fn temp_dir(name: &str) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "simp-export-loss-{}-{name}-{stamp}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn rich_doc() -> Document {
    let mut doc = Document::default();
    for (id, params) in [
        (
            "mesh.add_primitive",
            json!({"primitive": "cube", "size": 1.0}),
        ),
        ("select.all", json!({"mode": "face"})),
        ("hair.grow", json!({"count": 4})),
        ("paint.unwrap", json!({"resolution": 64})),
        (
            "paint.fill",
            json!({"channel": "base", "layer": 0, "color": "#cc2222"}),
        ),
        (
            "paint.fill",
            json!({"channel": "occlusion", "layer": 0, "value": 0.2}),
        ),
        (
            "paint.fill",
            json!({"channel": "emissive", "layer": 0, "color": "#22cc44"}),
        ),
        ("rig.auto_bone", json!({})),
        ("anim.add_preset", json!({"preset": "idle"})),
        ("marker.set", json!({"name": "Start", "time": 0.0})),
        (
            "hair.set_key",
            json!({"time": 0.0, "translate": [0.1, 0.0, 0.0]}),
        ),
        ("camera.set_key", json!({"time": 0.0, "distance": 3.0})),
        (
            "part.set_key",
            json!({"part": 0, "time": 0.0, "visible": false}),
        ),
        (
            "rig.pose",
            json!({
                "bone": 0,
                "rotation": [0.0, 0.0, 45.0],
                "translation": [0.1, 0.0, 0.0]
            }),
        ),
    ] {
        call(&mut doc, id, params);
    }
    doc
}

fn lost_ids(items: &Value) -> Vec<&str> {
    items
        .as_array()
        .expect("items")
        .iter()
        .map(|item| item["id"].as_str().expect("id"))
        .collect()
}

fn glb_json(bytes: &[u8]) -> Value {
    assert_eq!(&bytes[..4], b"glTF");
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    assert_eq!(&bytes[16..20], b"JSON");
    serde_json::from_slice(&bytes[20..20 + json_len]).expect("GLB JSON")
}

#[test]
fn report_matrix_uses_the_expected_items_and_order() {
    let doc = rich_doc();
    let glb = export_loss_report(&doc, ExportTarget::Glb).expect("GLB report");
    assert_eq!(
        glb.items
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        vec!["rig", "pose", "animation"]
    );
    let obj = export_loss_report(&doc, ExportTarget::Obj).expect("OBJ report");
    assert_eq!(
        obj.items
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        vec!["occlusion", "rig", "pose", "animation"]
    );
    let card = export_loss_report(&doc, ExportTarget::ImpostorCard).expect("card report");
    assert_eq!(
        card.items
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        vec!["mesh", "baked_pbr_maps", "hair", "rig", "pose", "animation"]
    );
    assert_eq!(
        card.plain_text(),
        "Exporting as impostor card will leave out:\n- Mesh geometry is lost: the card is one quad with a baked atlas.\n- Painted surface detail and separate PBR maps are lost: the card keeps only the flat mesh colour and hair.\n- Hair guides are lost: the card keeps only the rendered look.\n- Rig and skin weights are lost: this export does not carry a rig.\n- Current pose is lost: the export uses the rest shape.\n- Animation clips are lost: this export does not carry animation."
    );
    assert_eq!(
        export_loss_report(&doc, ExportTarget::VectorUvs).unwrap_err(),
        "Vector UVs export needs an unwrapped Vector document"
    );
}

#[test]
fn export_commands_refuse_without_creating_files_and_confirm_once() {
    let dir = temp_dir("flow");
    let mut doc = rich_doc();
    let before_mesh = doc.mesh.clone();
    let before_hair = doc.hair.clone();
    let before_history = doc.history.depth();

    // Invalid params fail before the loss preflight and set no report.
    let bad = run_with_report(
        &mut doc,
        "io.export",
        &json!({"path": dir.join("bad.stl").to_string_lossy(), "format": "stl"}),
    )
    .unwrap_err();
    assert!(
        bad.message.contains("unknown export format"),
        "{}",
        bad.message
    );
    assert_eq!(bad.report, None);
    assert!(!dir.join("bad.stl").exists());
    let bad = run_with_report(
        &mut doc,
        "io.export_impostor",
        &json!({"path": dir.join("bad-card").to_string_lossy(), "coverage": "side"}),
    )
    .unwrap_err();
    assert!(
        bad.message.contains("unknown card coverage"),
        "{}",
        bad.message
    );
    assert_eq!(bad.report, None);
    assert!(!dir.join("bad-card").exists());

    // GLB refusal: report JSON and plain text, nothing written.
    let glb_path = dir.join("model.glb");
    let glb_report = export_loss_report(&doc, ExportTarget::Glb).expect("GLB report");
    let refused = run_with_report(
        &mut doc,
        "io.export",
        &json!({"path": glb_path.to_string_lossy(), "format": "glb"}),
    )
    .unwrap_err();
    assert_eq!(refused.message, glb_report.plain_text());
    assert_eq!(refused.report, Some(glb_report.to_json()));
    assert!(doc.take_report().is_none(), "the failed report is taken");
    assert!(!glb_path.exists(), "a refused GLB writes nothing");
    assert_eq!(doc.mesh, before_mesh);
    assert_eq!(doc.hair, before_hair);
    assert_eq!(doc.history.depth(), before_history);

    // GLB confirmed: receipt JSON and one write.
    let glb_receipt = run_with_report(
        &mut doc,
        "io.export",
        &json!({
            "path": glb_path.to_string_lossy(),
            "format": "glb",
            "confirm_loss": true
        }),
    )
    .expect("confirmed GLB export");
    assert_eq!(glb_receipt["target"], "glb");
    assert_eq!(glb_receipt["path"], glb_path.to_string_lossy().as_ref());
    assert_eq!(glb_receipt["bake_resolution"], 64);
    assert_eq!(glb_receipt["files"], json!(["model.glb"]));
    assert_eq!(glb_receipt["confirmed_loss"], true);
    assert_eq!(
        lost_ids(&glb_receipt["lost"]),
        vec!["rig", "pose", "animation"]
    );
    assert!(glb_path.is_file());
    assert!(doc.take_report().is_none());
    assert_eq!(doc.mesh, before_mesh);
    assert_eq!(doc.hair, before_hair);
    assert_eq!(doc.history.depth(), before_history);

    // A no-loss GLB needs no confirmation and reports confirmed_loss false.
    let mut plain = Document::default();
    call(
        &mut plain,
        "mesh.add_primitive",
        json!({"primitive": "cube"}),
    );
    let plain_path = dir.join("plain.glb");
    let receipt = run_with_report(
        &mut plain,
        "io.export",
        &json!({"path": plain_path.to_string_lossy(), "format": "glb"}),
    )
    .expect("no-loss GLB export");
    assert_eq!(receipt["confirmed_loss"], false);
    assert_eq!(receipt["lost"], json!([]));
    assert!(receipt.get("bake_resolution").is_none());
    assert!(plain_path.is_file());
    let receipt = run_with_report(
        &mut plain,
        "io.export",
        &json!({
            "path": dir.join("plain-confirm.glb").to_string_lossy(),
            "format": "glb",
            "confirm_loss": true
        }),
    )
    .expect("confirm flag on no-loss export");
    assert_eq!(receipt["confirmed_loss"], false);

    // OBJ refusal and confirmation with whitespace in the stem.
    let obj_path = dir.join("painted model.obj");
    let obj_report = export_loss_report(&doc, ExportTarget::Obj).expect("OBJ report");
    let refused = run_with_report(
        &mut doc,
        "io.export",
        &json!({"path": obj_path.to_string_lossy(), "format": "obj"}),
    )
    .unwrap_err();
    assert_eq!(refused.message, obj_report.plain_text());
    assert_eq!(refused.report, Some(obj_report.to_json()));
    assert!(!obj_path.exists());
    assert!(!dir.join("painted model.mtl").exists());
    assert!(!dir.join("painted_model_base_color.png").exists());
    let obj_receipt = run_with_report(
        &mut doc,
        "io.export",
        &json!({
            "path": obj_path.to_string_lossy(),
            "format": "obj",
            "confirm_loss": true
        }),
    )
    .expect("confirmed OBJ export");
    assert_eq!(obj_receipt["target"], "obj");
    assert_eq!(obj_receipt["bake_resolution"], 64);
    assert_eq!(obj_receipt["confirmed_loss"], true);
    assert_eq!(
        lost_ids(&obj_receipt["lost"]),
        vec!["occlusion", "rig", "pose", "animation"]
    );
    let obj_files = obj_receipt["files"].as_array().expect("files");
    assert_eq!(
        obj_files
            .iter()
            .map(|file| file.as_str().unwrap())
            .collect::<Vec<_>>(),
        vec![
            "painted model.obj",
            "painted model.mtl",
            "painted_model_base_color.png",
            "painted_model_normal.png",
            "painted_model_roughness.png",
            "painted_model_metalness.png",
            "painted_model_emissive.png"
        ]
    );
    for file in obj_files {
        assert!(
            dir.join(file.as_str().unwrap()).is_file(),
            "missing OBJ output {file}"
        );
    }

    // Card refusal: nothing created, full report on failure.
    let card_dir = dir.join("card");
    let card_report = export_loss_report(&doc, ExportTarget::ImpostorCard).expect("card report");
    let refused = run_with_report(
        &mut doc,
        "io.export_impostor",
        &json!({
            "path": card_dir.to_string_lossy(),
            "views": "4x2",
            "cell": 128,
            "coverage": "hemi"
        }),
    )
    .unwrap_err();
    assert_eq!(refused.message, card_report.plain_text());
    assert_eq!(refused.report, Some(card_report.to_json()));
    assert!(!card_dir.exists(), "a refused card export creates nothing");
    assert!(doc.take_report().is_none());

    // Card confirmed: receipt files are the actual folder files, no bake
    // resolution.
    let receipt = run_with_report(
        &mut doc,
        "io.export_impostor",
        &json!({
            "path": card_dir.to_string_lossy(),
            "views": "4x2",
            "cell": 128,
            "coverage": "hemi",
            "confirm_loss": true
        }),
    )
    .expect("confirmed card export");
    assert_eq!(receipt["target"], "impostor_card");
    assert_eq!(receipt["path"], card_dir.to_string_lossy().as_ref());
    assert!(receipt.get("bake_resolution").is_none());
    assert_eq!(receipt["confirmed_loss"], true);
    assert_eq!(
        lost_ids(&receipt["lost"]),
        vec!["mesh", "baked_pbr_maps", "hair", "rig", "pose", "animation"]
    );
    let expected_files: Vec<Value> = simp_core::card::CARD_OUTPUT_FILES
        .iter()
        .map(|name| json!(name))
        .collect();
    assert_eq!(receipt["files"], Value::Array(expected_files));
    for file in simp_core::card::CARD_OUTPUT_FILES {
        assert!(card_dir.join(file).is_file(), "missing card output {file}");
    }

    // Pending reports are cleared by the next run, and set/take are private
    // state outside history.
    doc.set_report(json!({"old": true}));
    let cleared =
        run_with_report(&mut doc, "select.all", &json!({"mode": "face"})).expect("select.all");
    assert_eq!(cleared, Value::Null);
    assert!(doc.take_report().is_none());
    assert_eq!(doc.history.depth(), before_history);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn script_and_json_helpers_collect_reports_and_keep_the_old_wrappers() {
    let dir = temp_dir("script");
    let mut doc = Document::default();
    let missing_card = dir.join("missing-card");
    let refused = json!([
        {"id": "mesh.add_primitive", "primitive": "cube"},
        {"id": "select.all", "mode": "face"},
        {"id": "io.export_impostor", "path": missing_card.to_string_lossy()}
    ]);
    let error = run_script_with_reports(&mut doc, &refused).unwrap_err();
    assert!(
        error
            .message
            .starts_with("command 3: Exporting as impostor card will leave out:"),
        "{}",
        error.message
    );
    assert_eq!(
        error.report.as_ref().expect("failure report")["target"],
        "impostor_card"
    );
    assert_eq!(
        lost_ids(&error.report.as_ref().unwrap()["items"]),
        vec!["mesh"]
    );
    assert!(!missing_card.exists());

    let mut doc = Document::default();
    let glb_path = dir.join("script.glb");
    let script = json!({
        "version": 1,
        "commands": [
            {"id": "mesh.add_primitive", "primitive": "cube"},
            {"id": "io.export", "path": glb_path.to_string_lossy(), "format": "glb", "confirm_loss": true},
            {"id": "select.all", "mode": "face"}
        ]
    });
    let reports = run_script_with_reports(&mut doc, &script).expect("script reports");
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].index, 2);
    assert_eq!(reports[0].id, "io.export");
    assert_eq!(reports[0].report["target"], "glb");
    assert_eq!(reports[0].report["files"], json!(["script.glb"]));
    assert_eq!(reports[0].to_json()["index"], 2);
    assert!(doc.take_report().is_none());

    // The old wrapper still returns the command count and clears reports.
    let mut doc = Document::default();
    assert_eq!(run_script(&mut doc, &script).expect("old script"), 3);
    assert!(doc.take_report().is_none());
    assert_eq!(
        run_script_with_reports(&mut doc, &json!("bad"))
            .unwrap_err()
            .message,
        "bad script: expected a JSON object or array"
    );
    assert_eq!(
        run_script_with_reports(&mut doc, &json!({"version": 9, "commands": []}))
            .unwrap_err()
            .message,
        "unsupported script version: 9"
    );

    // Single JSON calls work in flat and nested form.
    let flat_glb = dir.join("flat.glb");
    let report = run_json_with_report(
        &mut doc,
        &json!({
            "id": "io.export",
            "path": flat_glb.to_string_lossy(),
            "format": "glb",
            "confirm_loss": true
        }),
    )
    .expect("flat JSON call");
    assert_eq!(report["target"], "glb");
    let nested_glb = dir.join("nested.glb");
    let report = run_json_with_report(
        &mut doc,
        &json!({
            "id": "io.export",
            "params": {
                "path": nested_glb.to_string_lossy(),
                "format": "glb",
                "confirm_loss": true
            }
        }),
    )
    .expect("nested JSON call");
    assert_eq!(report["files"], json!(["nested.glb"]));
    let error = run_json_with_report(&mut doc, &json!({"nope": 1})).unwrap_err();
    assert_eq!(error.message, "bad call: missing id");
    assert_eq!(error.report, None);
    let error = run_json_with_report(&mut doc, &json!({"id": "mesh.nope"})).unwrap_err();
    assert_eq!(error.message, "unknown command: mesh.nope");
    assert_eq!(error.report, None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_coverage_probe_confirms_preserved_and_lost_features() {
    let dir = temp_dir("coverage");
    let mut doc = rich_doc();
    let mesh = doc.effective_mesh().expect("mesh");
    let posed_min_x = {
        let posed = doc.deformed_positions().expect("deformed");
        posed
            .iter()
            .fold(f32::INFINITY, |min, point| min.min(point.x))
    };
    let rest_min_x = mesh
        .positions()
        .fold(f32::INFINITY, |min, point| min.min(point.x));
    assert!(
        posed_min_x < rest_min_x - 0.1,
        "the saved pose deforms the mesh"
    );

    // GLB keeps mesh, hair, base/ORM/normal/emissive maps, occlusion and
    // emissive. It drops rig, animation, pose (exports rest mesh) and timeline
    // data. rich_doc also sets markers, hair keys, camera keys and part
    // visibility keys; none of them appear in any loss report or export.
    let glb_path = dir.join("probe.glb");
    let receipt = run_with_report(
        &mut doc,
        "io.export",
        &json!({
            "path": glb_path.to_string_lossy(),
            "format": "glb",
            "confirm_loss": true
        }),
    )
    .expect("GLB export");
    assert_eq!(receipt["bake_resolution"], 64);
    let bytes = std::fs::read(&glb_path).expect("glb");
    let gltf = glb_json(&bytes);
    assert_eq!(gltf["images"].as_array().expect("images").len(), 4);
    assert_eq!(gltf["meshes"].as_array().expect("meshes").len(), 2);
    assert!(gltf.get("skins").is_none(), "no skin in GLB");
    assert!(gltf.get("animations").is_none(), "no animation in GLB");
    assert!(gltf.get("cameras").is_none(), "no camera in GLB");
    assert!(
        gltf["materials"][0].get("occlusionTexture").is_some(),
        "GLB carries occlusion"
    );
    assert!(
        gltf["materials"][0].get("emissiveTexture").is_some(),
        "GLB carries emissive"
    );
    let accessors = gltf["accessors"].as_array().expect("accessors");
    let mesh_positions = accessors
        .iter()
        .find(|accessor| accessor["type"] == "VEC3" && !accessor["min"].is_null())
        .expect("mesh POSITION accessor bounds");
    assert_eq!(mesh_positions["min"], json!([-0.5, -0.5, -0.5]));
    assert_eq!(mesh_positions["max"], json!([0.5, 0.5, 0.5]));
    assert!(
        !String::from_utf8_lossy(&bytes).contains("Start"),
        "timeline markers are not in GLB"
    );

    // OBJ keeps UVs, base/roughness/metalness/normal/emissive maps and hair.
    // It loses occlusion, rig, pose and animation.
    let obj_path = dir.join("probe.obj");
    let receipt = run_with_report(
        &mut doc,
        "io.export",
        &json!({
            "path": obj_path.to_string_lossy(),
            "format": "obj",
            "confirm_loss": true
        }),
    )
    .expect("OBJ export");
    assert_eq!(
        lost_ids(&receipt["lost"]),
        vec!["occlusion", "rig", "pose", "animation"]
    );
    let obj_text = std::fs::read_to_string(&obj_path).expect("obj");
    let mtl_text = std::fs::read_to_string(dir.join("probe.mtl")).expect("mtl");
    assert!(obj_text.contains("vt "));
    assert!(mtl_text.contains("map_Ke probe_emissive.png"));
    assert!(!mtl_text.to_ascii_lowercase().contains("occlusion"));
    for name in [
        "probe_base_color.png",
        "probe_normal.png",
        "probe_roughness.png",
        "probe_metalness.png",
        "probe_emissive.png",
    ] {
        assert!(dir.join(name).is_file(), "missing OBJ texture {name}");
    }
    let obj_face_lines = obj_text
        .lines()
        .filter(|line| line.starts_with("f "))
        .count();
    assert!(
        obj_face_lines > mesh.triangle_count(),
        "OBJ keeps hair ribbon faces: {obj_face_lines} face lines"
    );
    assert!(!obj_text.contains("JOINTS") && !obj_text.contains("WEIGHTS"));
    assert!(!obj_text.contains("Start"));

    // The card keeps hair triangles and a flat mesh look. Active paint is not
    // baked, and rig, pose and animation are not carried.
    let card_dir = dir.join("probe-card");
    let receipt = run_with_report(
        &mut doc,
        "io.export_impostor",
        &json!({
            "path": card_dir.to_string_lossy(),
            "views": "4x2",
            "cell": 128,
            "coverage": "hemi",
            "confirm_loss": true
        }),
    )
    .expect("card export");
    assert_eq!(
        lost_ids(&receipt["lost"]),
        vec!["mesh", "baked_pbr_maps", "hair", "rig", "pose", "animation"]
    );
    let descriptor: Value = serde_json::from_str(
        &std::fs::read_to_string(card_dir.join("impostor.json")).expect("card json"),
    )
    .expect("parse card json");
    assert_eq!(
        descriptor["hair_triangles"],
        doc.hair.triangle_count(),
        "card bakes hair triangles"
    );
    assert_eq!(descriptor["mesh_triangles"], mesh.triangle_count());
    for key in ["rig", "pose", "animation", "markers", "camera"] {
        assert!(
            descriptor.get(key).is_none(),
            "card descriptor has no {key}"
        );
    }
    let settings = simp_core::card::CardSettings {
        azimuth_views: 4,
        elevation_views: 2,
        cell: 128,
        coverage: simp_core::card::Coverage::Hemi,
    };
    let bake = simp_core::card::bake(&doc.effective_mesh().unwrap(), &doc.hair, settings)
        .expect("card bake");
    let default_color = [
        (linear_to_srgb(MESH_BASE_COLOR[0]) * 255.0) as u8,
        (linear_to_srgb(MESH_BASE_COLOR[1]) * 255.0) as u8,
        (linear_to_srgb(MESH_BASE_COLOR[2]) * 255.0) as u8,
    ];
    let mut painted_red = 0usize;
    let mut flat_default = 0usize;
    for pixel in bake.albedo.as_chunks::<4>().0 {
        if pixel[3] == 0 {
            continue;
        }
        if pixel[0] > 200 && pixel[1] < 80 && pixel[2] < 80 {
            painted_red += 1;
        }
        if pixel[..3] == default_color {
            flat_default += 1;
        }
    }
    assert_eq!(painted_red, 0, "card ignores the red base paint");
    assert!(flat_default > 0, "card bakes the flat default mesh colour");
    assert!(
        Channel::Occlusion.default_value() == 1.0 && doc.paint.channel_painted(Channel::Occlusion),
        "probe document has painted occlusion"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
