//! SIMP MCP dispatch layer and legacy stdio transport.
//!
//! MCP is deprecated in favor of the SIMP (Simple Integrated Modeling Program)
//! plugin in `plugins/simp/`, but MCP remains supported for legacy clients.
//! The plugin starts this server with `simp mcp`. Every tool call goes through
//! `simp_tools::COMMANDS` and the same `Document::run` path as the GUI and the
//! CLI.
//!
//! [`serve`] and [`handle_line`] speak newline-delimited JSON-RPC 2.0 on stdio:
//! `initialize`, `notifications/initialized`, `ping`, `tools/list` and
//! `tools/call` for `list_commands`, `get_command_schema`, `run_commands`,
//! `check_document` and `undo`. One open [`Document`] lives for the session.
//! Run it with `simp-mcp` or `simp mcp`.

use std::io::{self, BufRead, Write};

use serde_json::{Value, json};
use simp_tools::{Document, docs};

/// MCP tool names exposed by this dispatch layer.
pub const TOOLS: [&str; 5] = [
    "list_commands",
    "get_command_schema",
    "run_commands",
    "check_document",
    "undo",
];

/// List every command with its generated schema.
pub fn list_commands() -> Value {
    let tools = docs::tools_json_value();
    json!({
        "ok": true,
        "version": tools["version"],
        "interfaces": tools["interfaces"],
        "commands": tools["commands"],
    })
}

/// Return the generated schema entry for one command id.
pub fn get_command_schema(id: &str) -> Result<Value, String> {
    docs::command_entry(id).ok_or_else(|| format!("unknown command: {id}"))
}

/// Run one command with explicit params.
pub fn run_command(doc: &mut Document, id: &str, params: &Value) -> Result<Value, String> {
    simp_tools::run(doc, id, params)?;
    Ok(json!({"ok": true, "id": id}))
}

/// Run a script, an array of calls, or one call. Both nested `params` and flat
/// param objects are accepted, matching the AI docs and the CLI.
pub fn run_commands(doc: &mut Document, commands: &Value) -> Result<Value, String> {
    let count = simp_tools::run_script(doc, commands)?;
    Ok(json!({"ok": true, "commands": count}))
}

/// Check the open document: topology, planarity, normals, loose vertices,
/// empty scenes, hair counts, finite values and zero-area triangles.
pub fn check_document(doc: &Document) -> simp_core::CheckReport {
    simp_tools::check_document(doc)
}

/// JSON-RPC protocol version returned when the client does not ask for one.
pub const DEFAULT_PROTOCOL_VERSION: &str = "2024-11-05";

/// The MCP tool descriptions sent by `tools/list`.
pub fn tool_schemas() -> Value {
    json!([
        {
            "name": "list_commands",
            "description": "List every SIMP command with its generated schema.",
            "inputSchema": {"type": "object", "properties": {}}
        },
        {
            "name": "get_command_schema",
            "description": "Return the generated schema for one SIMP command id.",
            "inputSchema": {
                "type": "object",
                "properties": {"id": {"type": "string"}},
                "required": ["id"]
            }
        },
        {
            "name": "run_commands",
            "description": "Run a SIMP script, an array of commands, or one command on the open document.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "version": {"type": "integer", "enum": [1]},
                    "commands": {
                        "oneOf": [
                            {"type": "array", "items": {"type": "object"}},
                            {"type": "object"}
                        ]
                    }
                },
                "required": ["commands"]
            }
        },
        {
            "name": "check_document",
            "description": "Check the open document: topology, bounds and dimensions, planarity, normals, hair, paint, rig and areas.",
            "inputSchema": {"type": "object", "properties": {}}
        },
        {
            "name": "undo",
            "description": "Undo the last step of the open document.",
            "inputSchema": {"type": "object", "properties": {}}
        }
    ])
}

fn rpc_error(id: Value, code: i64, message: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": code, "message": message}
    })
    .to_string()
}

fn rpc_result(id: Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

/// Handle one newline-delimited JSON-RPC message on the open document.
/// Returns `None` for notifications and blank lines; every other message
/// returns one compact JSON response line without a trailing newline.
pub fn handle_line(doc: &mut Document, line: &str) -> Option<String> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let request: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(error) => {
            return Some(rpc_error(
                Value::Null,
                -32700,
                &format!("parse error: {error}"),
            ));
        }
    };
    let Some(object) = request.as_object() else {
        return Some(rpc_error(
            Value::Null,
            -32600,
            "invalid request: expected a JSON object",
        ));
    };
    let id = object.get("id").cloned();
    let method = object.get("method").and_then(Value::as_str);
    let params = object.get("params").cloned().unwrap_or_else(|| json!({}));
    let Some(method) = method else {
        return id.map(|id| rpc_error(id, -32600, "invalid request: missing method"));
    };
    // Notifications, including notifications/initialized and cancelled.
    let id = id?;
    match method {
        "initialize" => {
            let version = params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .filter(|version| !version.is_empty())
                .unwrap_or(DEFAULT_PROTOCOL_VERSION);
            Some(rpc_result(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {}},
                    "serverInfo": {
                        "name": "simp-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    },
                    "instructions": "SIMP MCP is deprecated in favor of the SIMP plugin but is still supported. One document stays open per session. Use run_commands, check_document, undo, list_commands and get_command_schema."
                }),
            ))
        }
        "ping" => Some(rpc_result(id, json!({}))),
        "tools/list" => Some(rpc_result(id, json!({"tools": tool_schemas()}))),
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Some(rpc_error(
                    id,
                    -32602,
                    "invalid params: tools/call needs a tool name",
                ));
            };
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let (text, is_error) = match dispatch_tool(doc, name, &arguments) {
                Ok(value) => (
                    serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string()),
                    false,
                ),
                Err(error) => (error, true),
            };
            Some(rpc_result(
                id,
                json!({
                    "content": [{"type": "text", "text": text}],
                    "isError": is_error
                }),
            ))
        }
        other => Some(rpc_error(id, -32601, &format!("method not found: {other}"))),
    }
}

/// Serve newline-delimited JSON-RPC on `reader` and `writer` until EOF.
pub fn serve<R: BufRead, W: Write>(mut reader: R, mut writer: W) -> io::Result<()> {
    let mut doc = Document::default();
    let mut line = String::new();
    loop {
        line.clear();
        let read = reader.read_line(&mut line)?;
        if read == 0 {
            return Ok(());
        }
        if let Some(response) = handle_line(&mut doc, &line) {
            writer.write_all(response.as_bytes())?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
    }
}

/// Dispatch one MCP tool by name.
pub fn dispatch_tool(doc: &mut Document, tool: &str, args: &Value) -> Result<Value, String> {
    match tool {
        "list_commands" => Ok(list_commands()),
        "get_command_schema" => {
            let id = args
                .get("id")
                .and_then(Value::as_str)
                .ok_or("get_command_schema needs an id")?;
            get_command_schema(id)
        }
        "run_commands" => {
            let commands = args.get("commands").unwrap_or(args);
            run_commands(doc, commands)
        }
        "check_document" => {
            let report = check_document(doc);
            serde_json::to_value(report)
                .map_err(|error| format!("cannot write check JSON: {error}"))
        }
        "undo" => {
            if doc.undo() {
                Ok(json!({"ok": true}))
            } else {
                Err("nothing to undo".to_string())
            }
        }
        _ => Err(format!("unknown MCP tool: {tool}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use simp_tools::COMMANDS;

    fn recipe_json() -> &'static str {
        include_str!("../../../docs/ai/RECIPES/10-grow-and-comb-hair.json")
    }

    fn grow_comb_script() -> Value {
        json!({
            "version": 1,
            "commands": [
                {"id": "mesh.add_primitive", "primitive": "icosphere", "size": 1.0},
                {"id": "select.all", "mode": "face"},
                {"id": "hair.set", "count": 16, "length": 0.25, "width": 0.01, "segments": 4, "curl": 0.1, "seed": 3, "color": "#3b2a1e", "roughness": 0.5},
                {"id": "hair.grow"},
                {"id": "hair.stroke", "tool": "comb", "radius": 0.5, "strength": 0.9, "falloff": "smooth", "smooth": false, "symmetry": {"x": false, "y": false, "z": false}, "dabs": [{"point": [0.0, 0.9, 0.0], "drag": [0.15, 0.0, 0.05], "guide": 0}]}
            ]
        })
    }

    #[test]
    fn mcp_lists_every_command_and_schema() {
        let listed = list_commands();
        assert_eq!(listed["interfaces"]["mcp"]["status"], "deprecated");
        assert_eq!(listed["interfaces"]["mcp"]["supported"], true);
        assert_eq!(listed["interfaces"]["plugin"]["status"], "supported");
        let entries = listed["commands"].as_array().expect("commands array");
        assert_eq!(entries.len(), COMMANDS.len());
        for cmd in COMMANDS {
            let schema = get_command_schema(cmd.id)
                .unwrap_or_else(|error| panic!("missing schema for {}: {error}", cmd.id));
            assert_eq!(schema["id"], cmd.id);
            assert_eq!(schema["title"], cmd.summary);
        }
        assert!(get_command_schema("nope.missing").is_err());
        assert_eq!(TOOLS.len(), 5);
    }

    #[test]
    fn mcp_dispatches_every_command_example_without_a_param_error() {
        for cmd in COMMANDS {
            let schema = get_command_schema(cmd.id).expect("schema");
            let example = schema["example"].clone();
            let mut doc = Document::default();
            let result = dispatch_tool(&mut doc, "run_commands", &json!({"commands": [example]}));
            if let Err(error) = result {
                assert!(
                    !error.contains("unknown command"),
                    "{} MCP dispatch: {error}",
                    cmd.id
                );
                assert!(
                    !error.contains("bad call: missing id"),
                    "{} MCP dispatch: {error}",
                    cmd.id
                );
                assert!(
                    !error.contains("bad params"),
                    "{} example does not match its handler: {error}",
                    cmd.id
                );
            }
        }
        let _ = std::fs::remove_file("/tmp/simp-example.simp");
        let _ = std::fs::remove_file("/tmp/simp-example.glb");
    }

    #[test]
    fn mcp_hair_commands_grow_and_comb_a_sphere() {
        let mut doc = Document::default();
        let result = run_commands(&mut doc, &grow_comb_script()).expect("MCP hair script succeeds");
        assert_eq!(result["ok"], true);
        assert_eq!(result["commands"], 5);
        assert_eq!(doc.hair.guide_count(), 16);
        assert_eq!(doc.hair.settings().segments, 4);
        assert_eq!(doc.hair.triangle_count(), 16 * 4 * 2);

        let mut grow_only = grow_comb_script();
        let stroke = grow_only["commands"]
            .as_array_mut()
            .expect("commands array")
            .pop()
            .expect("stroke command");
        let stroke_params = stroke.as_object().expect("stroke object").clone();
        let mut stroke_params = serde_json::Value::Object(stroke_params);
        stroke_params.as_object_mut().expect("params").remove("id");

        let mut doc = Document::default();
        run_commands(&mut doc, &grow_only).expect("grow script");
        let before_comb = doc.hair.clone();
        let result = run_command(&mut doc, "hair.stroke", &stroke_params).expect("comb works");
        assert_eq!(result["ok"], true);
        assert_eq!(result["id"], "hair.stroke");
        assert_ne!(doc.hair, before_comb);
        for (old, new) in before_comb.guides().iter().zip(doc.hair.guides()) {
            assert!(old.root().distance(new.root()) < 1e-5);
        }

        let undo = dispatch_tool(&mut doc, "undo", &json!({})).expect("undo works");
        assert_eq!(undo["ok"], true);
        assert_eq!(doc.hair, before_comb);

        let listed = dispatch_tool(&mut doc, "list_commands", &json!({})).expect("list tool");
        assert_eq!(
            listed["commands"].as_array().expect("array").len(),
            COMMANDS.len()
        );
        let schema = dispatch_tool(&mut doc, "get_command_schema", &json!({"id": "hair.grow"}))
            .expect("schema tool");
        assert_eq!(schema["id"], "hair.grow");
        let report = dispatch_tool(&mut doc, "check_document", &json!({})).expect("check tool");
        assert_eq!(report["ok"], true);
        assert_eq!(report["guides"], 16);
        assert_eq!(report["hair_triangles"], 16 * 4 * 2);
        assert_eq!(report["non_planar_faces"], 0);
        assert_eq!(report["flipped_edges"], 0);
        assert_eq!(report["inside_out_components"], 0);
        assert_eq!(report["zero_volume_components"], 0);
        assert_eq!(report["loose_verts"], 0);
        assert_eq!(
            dispatch_tool(&mut doc, "nope", &json!({})).unwrap_err(),
            "unknown MCP tool: nope"
        );
    }

    #[test]
    fn mcp_stdio_transport_initializes_lists_and_runs_tools() {
        let mut doc = Document::default();
        let init: Value = serde_json::from_str(
            &handle_line(
                &mut doc,
                r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#,
            )
            .expect("initialize reply"),
        )
        .expect("JSON");
        assert_eq!(init["jsonrpc"], "2.0");
        assert_eq!(init["id"], 1);
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(init["result"]["serverInfo"]["name"], "simp-mcp");
        assert!(init["result"]["capabilities"]["tools"].is_object());
        assert_eq!(
            handle_line(
                &mut doc,
                r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            ),
            None,
            "notifications get no reply"
        );
        let ping_line = handle_line(&mut doc, r#"{"jsonrpc":"2.0","id":"p","method":"ping"}"#)
            .expect("ping reply");
        let ping: Value = serde_json::from_str(&ping_line).expect("JSON");
        assert_eq!(ping["id"], "p");
        assert_eq!(ping["result"], json!({}));
        let list: Value = serde_json::from_str(
            &handle_line(
                &mut doc,
                r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            )
            .expect("list reply"),
        )
        .expect("JSON");
        let names: Vec<&str> = list["result"]["tools"]
            .as_array()
            .expect("tools array")
            .iter()
            .map(|tool| tool["name"].as_str().expect("tool name"))
            .collect();
        assert_eq!(names, TOOLS);
        for tool in list["result"]["tools"].as_array().expect("tools") {
            assert_eq!(tool["inputSchema"]["type"], "object");
        }
        let call = json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "run_commands",
                "arguments": {"commands": [
                    {"id": "mesh.add_primitive", "primitive": "cube", "poly": "high"},
                    {"id": "select.faces", "by": "normal", "axis": "+Y"}
                ]}
            }
        });
        let reply: Value =
            serde_json::from_str(&handle_line(&mut doc, &call.to_string()).expect("call reply"))
                .expect("JSON");
        assert_eq!(reply["result"]["isError"], false);
        assert_eq!(reply["result"]["content"][0]["type"], "text");
        assert_eq!(doc.mesh.face_count(), 6);
        assert_eq!(doc.selection.faces.len(), 1);

        let check: Value = serde_json::from_str(
            &handle_line(
                &mut doc,
                r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"check_document","arguments":{}}}"#,
            )
            .expect("check reply"),
        )
        .expect("JSON");
        assert_eq!(check["result"]["isError"], false);
        let report: Value = serde_json::from_str(
            check["result"]["content"][0]["text"]
                .as_str()
                .expect("check text"),
        )
        .expect("check JSON");
        assert_eq!(report["ok"], true);
        assert_eq!(report["faces"], 6);

        let bad_tool: Value = serde_json::from_str(
            &handle_line(
                &mut doc,
                r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"nope","arguments":{}}}"#,
            )
            .expect("bad tool reply"),
        )
        .expect("JSON");
        assert_eq!(bad_tool["result"]["isError"], true);
        assert!(
            bad_tool["result"]["content"][0]["text"]
                .as_str()
                .expect("error text")
                .contains("unknown MCP tool: nope")
        );

        let parse: Value =
            serde_json::from_str(&handle_line(&mut doc, "{not json").expect("parse error reply"))
                .expect("JSON");
        assert_eq!(parse["error"]["code"], -32700);
        assert_eq!(parse["id"], Value::Null);
        let unknown: Value = serde_json::from_str(
            &handle_line(
                &mut doc,
                r#"{"jsonrpc":"2.0","id":6,"method":"resources/list"}"#,
            )
            .expect("unknown method reply"),
        )
        .expect("JSON");
        assert_eq!(unknown["error"]["code"], -32601);
        let missing_name: Value = serde_json::from_str(
            &handle_line(
                &mut doc,
                r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{}}"#,
            )
            .expect("invalid params reply"),
        )
        .expect("JSON");
        assert_eq!(missing_name["error"]["code"], -32602);
    }

    #[test]
    fn mcp_stdio_serve_processes_lines_and_keeps_one_document() {
        let input = [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"run_commands","arguments":{"commands":[{"id":"mesh.add_primitive","primitive":"cube"}]}}}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"check_document","arguments":{}}}"#,
        ]
        .join("\n")
            + "\n";
        let mut output = Vec::new();
        serve(io::Cursor::new(input.as_bytes()), &mut output).expect("stdio serve");
        let text = String::from_utf8(output).expect("utf-8 output");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines.len(),
            3,
            "one reply per request, none for notifications"
        );
        let init: Value = serde_json::from_str(lines[0]).expect("init JSON");
        assert_eq!(init["result"]["protocolVersion"], DEFAULT_PROTOCOL_VERSION);
        let run: Value = serde_json::from_str(lines[1]).expect("run JSON");
        assert_eq!(run["result"]["isError"], false);
        let check: Value = serde_json::from_str(lines[2]).expect("check JSON");
        let report: Value = serde_json::from_str(
            check["result"]["content"][0]["text"]
                .as_str()
                .expect("report text"),
        )
        .expect("report JSON");
        assert_eq!(report["faces"], 6);
        assert_eq!(report["ok"], true);
    }

    #[test]
    fn mcp_runs_the_hair_recipe() {
        let script: Value = serde_json::from_str(recipe_json()).expect("recipe JSON");
        let mut doc = Document::default();
        let result = run_commands(&mut doc, &script).expect("recipe runs through MCP");
        assert_eq!(result["commands"], 5);
        assert_eq!(doc.hair.guide_count(), 96);
        assert_eq!(doc.hair.settings().segments, 5);
        assert_eq!(doc.hair.settings().seed, 7);
        assert_eq!(doc.hair.triangle_count(), 96 * 5 * 2);
        assert!(doc.mesh.triangle_count() > 0);
    }
}
