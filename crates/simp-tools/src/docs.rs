//! Generated AI documentation for the command registry.
//!
//! `COMMANDS` is the source of truth for command ids and summaries. Each
//! command also has one metadata entry here for `TOOLS.json` and `MANUAL.md`.
//! The inventory tests fail if the two lists differ or if checked-in docs
//! drift from the generated text.

use std::path::Path;

use serde_json::{Map, Value, json};

use simp_core::mesh::ops::{BEVEL_PROFILE_DEFAULT, BEVEL_PROFILE_MAX, BEVEL_PROFILE_MIN};

use crate::{COMMANDS, command};

/// Version of the `TOOLS.json` format and of script files.
///
/// The top-level `interfaces` object is additive metadata in version 1; scripts
/// with `"version": 1` stay valid.
pub const TOOLS_VERSION: u32 = 1;

const PLUGIN_NAME: &str = "SIMP (Simple Integrated Modeling Program) plugin";
const PLUGIN_STATUS: &str = "supported";
const PLUGIN_NOTE: &str = "Drop the portable Agent Plugins package in `plugins/simp/` into your project (link or copy the folder); it bundles the SIMP skill and starts the `simp` MCP server with `simp mcp`. Requires `simp` on PATH. The MCP session holds one empty document and has no open or save tool: run the script with `run_commands`, then run `io.save` with a `path` through `run_commands` to write the `.simp` package; run `io.load` with a `path` through `run_commands` to load an existing file.";
const MCP_STATUS: &str = "deprecated";
const MCP_NOTE: &str = "MCP is deprecated in favor of the SIMP plugin, but still supported. The MCP dispatch layer exposes `list_commands`, `get_command_schema`, `run_commands`, `check_document` and `undo`. `simp mcp` (or the `simp-mcp` binary) starts the legacy JSON-RPC 2.0 stdio server; the plugin uses the same server.";
const CLI_NOTE: &str = "CLI is the current supported path for scripts, checks, shots and probes with `simp run`, `simp cmd`, `simp check`, `simp shot`, `simp docs` and `simp mcp`; the plugin uses the same CLI and command registry.";

struct CommandMeta {
    undo: &'static str,
    preconditions: Vec<&'static str>,
    params: Value,
    example: Value,
}

/// Build one flat script call: `{"id": "...", ...params}`.
/// A command with its own `id` parameter uses the nested `params` form.
fn example(id: &str, params: Value) -> Value {
    let mut out = Map::new();
    out.insert("id".to_string(), Value::String(id.to_string()));
    if let Value::Object(params) = params {
        if params.contains_key("id") {
            out.insert("params".to_string(), Value::Object(params));
        } else {
            for (key, value) in params {
                out.insert(key, value);
            }
        }
    }
    Value::Object(out)
}

fn plain(id: &str) -> Value {
    example(id, json!({}))
}

fn primitive_param_schema() -> Value {
    json!({
        "type": "string",
        "enum": ["cube", "plane", "cylinder", "cone", "icosphere", "quadsphere"],
        "description": "cube, icosphere and quadsphere are centred on the origin; the plane lies at y = 0 facing +Y; cylinder and cone stand on y = 0 around the Y axis"
    })
}

fn primitive_size_schema() -> Value {
    json!({
        "type": "float",
        "unit": "m",
        "default": 1.0,
        "description": "cube edge length, plane side length on X and Z, cylinder or cone height (base radius is half of size), or sphere diameter. Cube and spheres span -size/2..size/2 on Y; plane, cylinder and cone span 0..size on Y. All are centred on X and Z; must be greater than 0"
    })
}

fn primitive_poly_schema() -> Value {
    json!({
        "type": "string",
        "enum": ["low", "high"],
        "default": "low",
        "description": "low is the default game-ready budget; high adds rim sides or grid segments where the shape has them"
    })
}

fn metadata(id: &str) -> Option<CommandMeta> {
    let (undo, preconditions, params, example) = match id {
        "mesh.add_primitive" => (
            "snapshot",
            vec![],
            json!({
                "primitive": primitive_param_schema(),
                "size": primitive_size_schema(),
                "poly": primitive_poly_schema()
            }),
            example(
                "mesh.add_primitive",
                json!({"primitive": "cube", "size": 1.0, "poly": "low"}),
            ),
        ),
        "mesh.append_primitive" => (
            "snapshot",
            vec![],
            json!({
                "primitive": primitive_param_schema(),
                "size": primitive_size_schema(),
                "poly": primitive_poly_schema(),
                "translate": {
                    "type": "vec3",
                    "unit": "m",
                    "description": "Optional offset in metres from the primitive's normal origin placement. When omitted, a non-empty mesh places the new shape beside its +X bounds with a gap of 0.05 m (or 10% of size when larger) and its lowest point at y = 0; an empty mesh uses the normal origin placement. New faces become the selection"
                }
            }),
            example(
                "mesh.append_primitive",
                json!({
                    "primitive": "cube",
                    "size": 0.5,
                    "poly": "low",
                    "translate": [0.0, 0.25, 0.0]
                }),
            ),
        ),
        "mesh.generate" => (
            "snapshot",
            vec![],
            json!({
                "kind": {
                    "type": "string",
                    "enum": simp_core::generate::KINDS,
                    "description": "bushy_tree is the former tree; leafy_tree builds a bare trunk and branches and grows Hair > Leaves foliage on the branch ends; furry creatures (quadruped, dog, cat, bear, fox, koala, capybara, biped, biped_sasquatch) and carpet grow Hair > Fur; branch count, shape, part counts and leaf settings follow the seed"
                },
                "seed": {"type": "int", "range": [0u32, 4_294_967_295u32], "default": 0},
                "size": {"type": "float", "unit": "m", "range": [0.05, 100.0], "default": 1.0},
                "poly": {
                    "type": "string",
                    "enum": ["low", "high"],
                    "default": "low",
                    "description": "low is the default game-ready budget; high doubles tube and cone sides, adds one ellipsoid subdivision and doubles shell ribs"
                },
                "paint_mode": {
                    "type": "string",
                    "enum": ["pixel", "vector"],
                    "description": "Optional paint mode for generated paint. Uses the current mode when omitted; when no mode is set, a generator that adds paint fails without it. A bad name or a mode change with paint content fails before generating. Without paint, the mode still changes only when paint is empty; use paint.mode or paint_mode with paint enabled"
                },
                "paint": {
                    "type": "bool or object",
                    "description": "Optional generated paint: false or omitted adds no paint; true uses the recommended colours and pattern. An object accepts mode, colors and pattern: mode is pixel or vector; colors maps the kind's three colour keys to #rrggbb colours (for example bushy_tree uses leaves, trunk and fruit, and mushroom uses cap, stem and spots); pattern is one of solid, stripes, spots, checker, scales, waves or chevrons (aliases bands, checks, shingles, wave and chevron; only patterns the kind offers). When enabled, mode defaults to paint_mode or the current mode and fails if no mode is set. Omitted colors and pattern use the recommended defaults for the kind. Solid paints each face region flat; patterned recipes paint smooth shapes that continue across faces (Pixel samples the 4x4 in-chart grid; Vector adds editable clipped polygons over the opaque face colours). Existing paint on earlier faces stays unchanged. When the mesh has no active paint, it is unwrapped at 1024 px and only the new faces are painted",
                    "properties": {
                        "mode": {
                            "type": "string",
                            "enum": ["pixel", "vector"],
                            "description": "Optional paint mode; must agree with paint_mode when both are given"
                        },
                        "colors": {
                            "type": "object",
                            "description": "Optional map from the generator kind's colour keys to #rrggbb colour strings. Each kind has three keys; for example bushy_tree uses leaves, trunk and fruit, mushroom uses cap, stem and spots, and plant uses leaves, stem and blossom. Unknown keys fail and list the valid keys; omitted keys use the kind defaults",
                            "additionalProperties": {
                                "type": "string",
                                "pattern": "^#[0-9a-fA-F]{6}$"
                            }
                        },
                        "pattern": {
                            "type": "string",
                            "enum": simp_core::generate::GeneratorPattern::ALL.map(|pattern| pattern.name()),
                            "description": "Optional recipe pattern; only patterns the kind offers work. Accepted aliases are bands (stripes), checks (checker), shingles (scales), wave (waves) and chevron (chevrons); omitted uses the kind's recommended pattern"
                        }
                    }
                }
            }),
            example(
                "mesh.generate",
                json!({"kind": "bushy_tree", "seed": 7, "size": 1.0, "poly": "low"}),
            ),
        ),
        "mesh.extrude" => (
            "snapshot",
            vec!["selection has faces"],
            json!({
                "distance": {
                    "type": "float",
                    "unit": "m",
                    "default": 0.1,
                    "description": "positive pulls the selected faces out along their area-weighted region normal; negative pushes them in; use a non-zero distance (zero leaves zero-area side faces and fails check). The moved top faces stay selected"
                }
            }),
            example("mesh.extrude", json!({"distance": 0.1})),
        ),
        "mesh.inset" => (
            "snapshot",
            vec!["selection has faces"],
            json!({
                "thickness": {"type": "float", "unit": "m", "default": 0.1}
            }),
            example("mesh.inset", json!({"thickness": 0.1})),
        ),
        "mesh.auto_mesh" => (
            "snapshot",
            vec!["selection touches at least two separate pieces"],
            json!({
                "bridge_distance": {
                    "type": "float",
                    "unit": "m",
                    "range": [
                        simp_core::ops::AUTO_MESH_BRIDGE_DISTANCE_MIN,
                        simp_core::ops::AUTO_MESH_BRIDGE_DISTANCE_MAX
                    ],
                    "default": simp_core::ops::AUTO_MESH_BRIDGE_DISTANCE_DEFAULT,
                    "description": "Largest surface gap in metres between facing faces of two pieces that a bridge may span. Raise it when the selected objects are farther apart than the bridge distance"
                },
                "smooth": {
                    "type": "bool",
                    "default": true,
                    "description": "Taubin smooth the new bridge joint vertices without shrinking the shapes"
                },
                "smooth_iterations": {
                    "type": "int",
                    "range": [1, simp_core::ops::AUTO_MESH_SMOOTH_ITERATIONS_MAX],
                    "default": simp_core::ops::AUTO_MESH_SMOOTH_ITERATIONS_DEFAULT,
                    "description": "Taubin smoothing passes on the new bridge joint vertices; used when smooth is true"
                },
                "poly": {
                    "type": "string",
                    "enum": ["tris", "quads"],
                    "default": "quads",
                    "description": "Preferred poly type for the merged shape: quads keeps quads where they stay planar and splits bent quads into triangles; tris triangulates every face of the merged shape"
                }
            }),
            example(
                "mesh.auto_mesh",
                json!({
                    "bridge_distance": 0.25,
                    "smooth": true,
                    "smooth_iterations": 2,
                    "poly": "quads"
                }),
            ),
        ),
        "mesh.bevel" => (
            "snapshot",
            vec![
                "selection has edges (bevel needs edges, not faces; after mesh.extrude run select.all mode edge)",
            ],
            json!({
                "width": {"type": "float", "unit": "m", "default": 0.02},
                "segments": {"type": "int", "range": [1, 4], "default": 1},
                "profile": {
                    "type": "float",
                    "range": [BEVEL_PROFILE_MIN, BEVEL_PROFILE_MAX],
                    "default": BEVEL_PROFILE_DEFAULT,
                    "description": "0.25 is a flat chamfer, 0.5 is a circular arc at right angles, lower is concave, higher is convex"
                }
            }),
            example(
                "mesh.bevel",
                json!({"width": 0.02, "segments": 1, "profile": 0.5}),
            ),
        ),
        "mesh.loop_cut" => (
            "snapshot",
            vec!["selection has edges"],
            json!({
                "position": {"type": "float", "range": [0.0, 1.0], "default": 0.5}
            }),
            example("mesh.loop_cut", json!({"position": 0.5})),
        ),
        "mesh.delete" => (
            "snapshot",
            vec!["selection is not empty"],
            json!({}),
            plain("mesh.delete"),
        ),
        "mesh.merge_by_distance" => (
            "snapshot",
            vec!["mesh has geometry"],
            json!({
                "distance": {"type": "float", "unit": "m", "default": 0.001}
            }),
            example("mesh.merge_by_distance", json!({"distance": 0.001})),
        ),
        "mesh.mirror" => (
            "snapshot",
            vec!["mesh has geometry"],
            json!({
                "axis": {"type": "string", "enum": ["x", "y", "z"], "default": "x"},
                "weld": {"type": "bool", "default": true}
            }),
            example("mesh.mirror", json!({"axis": "x", "weld": true})),
        ),
        "mesh.transform" => (
            "snapshot",
            vec!["selection is not empty"],
            json!({
                "translate": {"type": "vec3", "unit": "m", "default": [0.0, 0.0, 0.0]},
                "rotate": {"type": "vec3", "unit": "deg", "default": [0.0, 0.0, 0.0]},
                "scale": {
                    "type": "float",
                    "default": 1.0,
                    "description": "must be greater than 0"
                },
                "pivot": {"type": "string", "enum": ["selection", "origin"], "default": "selection"}
            }),
            example(
                "mesh.transform",
                json!({
                    "translate": [0.0, 0.5, 0.0],
                    "rotate": [0.0, 0.0, 0.0],
                    "scale": 1.0,
                    "pivot": "selection"
                }),
            ),
        ),
        "mesh.draw" => (
            "snapshot",
            vec!["mesh has faces"],
            json!({
                "shape": {
                    "type": "string",
                    "enum": ["line", "rect", "circle", "arc", "bezier", "polyline"],
                    "default": "rect",
                    "description": "line: two points with close false (or three or more points with close true); rect: two opposite corners; circle: centre and one rim point; arc: centre, start point and end point; bezier: exactly four points, start, two handles and end point (sampled into straight edges); polyline: points in order"
                },
                "plane_origin": {
                    "type": "vec3",
                    "unit": "m",
                    "default": [0.0, 0.0, 0.0],
                    "description": "A point on the drawing plane; used by rect, circle, arc and bezier (line and polyline do not check points against it)"
                },
                "plane_normal": {
                    "type": "vec3",
                    "default": [0.0, 1.0, 0.0],
                    "description": "Plane normal; used by rect, circle, arc and bezier. Line and polyline do not check points against it, but it must be non-zero"
                },
                "points": {
                    "type": "vec3[]",
                    "unit": "m",
                    "min_items": 2,
                    "description": "World points in metres. Rect, circle, arc and bezier points must lie on the plane; line and polyline can cross several faces. A closed shape (rect, circle, or line/polyline/bezier with close true) leaves the new faces inside it selected; an open line, arc or bezier leaves the new faces it cut selected"
                },
                "segments": {
                    "type": "int",
                    "range": [3, 64],
                    "default": 8,
                    "description": "Circle sides, arc steps or Bezier steps"
                },
                "close": {
                    "type": "bool",
                    "default": true,
                    "description": "Join the last point to the first for line, polyline and bezier (a closed bezier adds one straight edge from end to start); ignored by rect, circle and arc. Default true: a two-point line needs close false, because a closed path needs at least three points"
                },
                "separate": {
                    "type": "bool",
                    "default": false,
                    "description": "true gives each side of a seam that runs around the body its own copy, so the parts come apart; false only cuts the surface"
                }
            }),
            example(
                "mesh.draw",
                json!({
                    "shape": "rect",
                    "plane_origin": [0.0, 0.5, 0.0],
                    "plane_normal": [0.0, 1.0, 0.0],
                    "points": [[-0.15, 0.5, -0.15], [0.15, 0.5, 0.15]],
                    "segments": 8,
                    "close": true,
                    "separate": false
                }),
            ),
        ),
        "surface.curve.add" => (
            "snapshot",
            vec!["the face exists and the curve stays on that face"],
            json!({
                "face": {"type": "int", "range": [0u32, 4_294_967_295u32], "description": "Face index that owns the curve; no mesh topology changes"},
                "points": {
                    "type": "vec2[]",
                    "min_items": 4,
                    "description": "Exactly four [u, v] control points in face-local coordinates: start, two handles and end. The frame origin is the face centroid, u runs along the face's first edge and v is face normal cross u. The sampled curve must stay inside that face"
                },
                "closed": {"type": "bool", "default": false, "description": "Join the end point to the start point with a straight closing edge; the closing edge must also stay inside the face"},
                "color": {"type": "string", "default": "#ff3746", "description": "Optional line colour as #rrggbb for this curve; used when no surface curve style keys exist"},
                "width": {"type": "float", "range": [0.0, 1024.0], "unit": "px", "default": 4.0, "description": "Optional line width in pixels for this curve; used when no surface curve style keys exist"}
            }),
            example(
                "surface.curve.add",
                json!({
                    "face": 4,
                    "points": [[-0.3, 0.0], [-0.1, 0.35], [0.1, -0.35], [0.3, 0.0]],
                    "closed": false,
                    "color": "#ff3746",
                    "width": 4.0
                }),
            ),
        ),
        "surface.curve.remove" => (
            "snapshot",
            vec!["a surface curve with that id exists"],
            json!({
                "id": {"type": "int", "description": "Stable surface curve id returned by surface.curve.add"}
            }),
            example("surface.curve.remove", json!({"id": 1})),
        ),
        "surface.curve.set_style" => (
            "snapshot",
            vec!["a surface curve with that id exists"],
            json!({
                "id": {"type": "int", "description": "Stable surface curve id returned by surface.curve.add"},
                "color": {"type": "string", "description": "Optional line colour as #rrggbb; omitted keeps the curve's colour"},
                "width": {"type": "float", "range": [0.0, 1024.0], "unit": "px", "description": "Optional line width in pixels; omitted keeps the curve's width"}
            }),
            example(
                "surface.curve.set_style",
                json!({"id": 1, "color": "#ff3746", "width": 10.0}),
            ),
        ),
        "surface.curve.bake" => (
            "snapshot",
            vec![
                "at least one surface curve exists",
                "every curve can split its face",
            ],
            json!({}),
            plain("surface.curve.bake"),
        ),
        "surface.curve.set_key" => (
            "snapshot",
            vec!["at least one surface curve exists"],
            json!({
                "time": {"type": "float", "unit": "s", "range": [0.0, 600.0]},
                "visible": {"type": "bool", "description": "Optional visible flag; false hides every surface curve from this key onward"},
                "opacity": {"type": "float", "range": [0.0, 1.0], "description": "Optional line opacity; fades between keys"},
                "color": {"type": "string", "description": "Optional line colour as #rrggbb; interpolates between keys"},
                "width": {"type": "float", "range": [0.0, 1024.0], "unit": "px", "description": "Optional line width in pixels; interpolates between keys"}
            }),
            example(
                "surface.curve.set_key",
                json!({
                    "time": 4.0,
                    "visible": true,
                    "opacity": 1.0,
                    "color": "#ff3746",
                    "width": 10.0
                }),
            ),
        ),
        "surface.curve.remove_key" => (
            "snapshot",
            vec!["a surface curve style key exists within 0.05 s of time"],
            json!({
                "time": {"type": "float", "unit": "s", "range": [0.0, 600.0]}
            }),
            example("surface.curve.remove_key", json!({"time": 4.0})),
        ),
        "surface.curve.move_key" => (
            "snapshot",
            vec!["a surface curve style key exists within 0.05 s of from"],
            json!({
                "from": {"type": "float", "unit": "s", "range": [0.0, 600.0], "description": "Current key time to find; the nearest key within 0.05 s moves"},
                "to": {"type": "float", "unit": "s", "range": [0.0, 600.0], "description": "New key time; a key already within 0.0001 s at this time is replaced"}
            }),
            example("surface.curve.move_key", json!({"from": 0.0, "to": 1.0})),
        ),
        "surface.curve.clear_keys" => (
            "snapshot",
            vec!["surface curve style keys exist"],
            json!({}),
            plain("surface.curve.clear_keys"),
        ),
        "mesh.split_face" => (
            "snapshot",
            vec!["mesh has faces"],
            json!({
                "points": {"type": "vec3[]", "unit": "m", "min_items": 3},
                "weld": {"type": "bool", "default": true},
                "separate": {"type": "bool", "default": false}
            }),
            example(
                "mesh.split_face",
                json!({
                    "points": [
                        [0.0, 1.0, 0.0],
                        [0.3, 1.0, 0.0],
                        [0.3, 1.0, 0.3],
                        [0.0, 1.0, 0.3]
                    ],
                    "weld": true,
                    "separate": false
                }),
            ),
        ),
        "mesh.push_pull" => (
            "snapshot",
            vec!["selection has faces"],
            json!({
                "distance": {"type": "float", "unit": "m", "default": 0.1},
                "along_normals": {"type": "bool", "default": true},
                "miter": {"type": "bool", "default": true}
            }),
            example(
                "mesh.push_pull",
                json!({"distance": 0.1, "along_normals": true, "miter": true}),
            ),
        ),
        "mesh.cut" => (
            "snapshot",
            vec!["mesh has faces"],
            json!({
                "points": {"type": "vec3[]", "unit": "m", "min_items": 2},
                "plane_normal": {"type": "vec3", "default": [0.0, 1.0, 0.0]},
                "keep": {
                    "type": "string",
                    "enum": ["both", "left", "right"],
                    "default": "both"
                },
                "separate": {"type": "bool", "default": false}
            }),
            example(
                "mesh.cut",
                json!({
                    "points": [[0.0, 0.5, 0.0], [1.0, 0.5, 0.0]],
                    "plane_normal": [0.0, 1.0, 0.0],
                    "keep": "both",
                    "separate": false
                }),
            ),
        ),
        "mesh.slice" => (
            "snapshot",
            vec!["mesh has faces"],
            json!({
                "point": {"type": "vec3", "unit": "m"},
                "plane_normal": {"type": "vec3", "default": [0.0, 1.0, 0.0]}
            }),
            example(
                "mesh.slice",
                json!({"point": [0.0, 0.0, 0.0], "plane_normal": [0.0, 1.0, 0.0]}),
            ),
        ),
        "mesh.tessellate" => (
            "snapshot",
            vec![
                "mesh has geometry",
                "selection has faces when target is selection",
            ],
            json!({
                "levels": {"type": "int", "range": [0, 3], "default": 1},
                "target": {
                    "type": "string",
                    "enum": ["whole", "selection"],
                    "default": "whole"
                },
                "bake": {
                    "type": "bool",
                    "default": true,
                    "description": "false sets the live preview instead of baking into the cage; preview changes are not undo steps"
                }
            }),
            example(
                "mesh.tessellate",
                json!({"levels": 1, "target": "whole", "bake": true}),
            ),
        ),
        "smooth.shade" => (
            "snapshot",
            vec!["mesh has geometry"],
            json!({
                "angle_deg": {"type": "float", "unit": "deg", "range": [0.0, 180.0], "default": 30.0}
            }),
            example("smooth.shade", json!({"angle_deg": 30})),
        ),
        "smooth.edge" => (
            "snapshot",
            vec!["selection has edges"],
            json!({
                "state": {
                    "type": "string",
                    "enum": ["auto", "sharp", "smooth"],
                    "default": "sharp"
                }
            }),
            example("smooth.edge", json!({"state": "sharp"})),
        ),
        "smooth.taubin" => (
            "snapshot",
            vec!["mesh has geometry"],
            json!({
                "iterations": {"type": "int", "range": [1, 20], "default": 1}
            }),
            example("smooth.taubin", json!({"iterations": 1})),
        ),
        "cloth.convert" => (
            "snapshot",
            vec!["open shell faces selected"],
            json!({
                "resolution": {"type": "float", "unit": "m", "default": 0.12}
            }),
            example("cloth.convert", json!({"resolution": 0.12})),
        ),
        "cloth.drop" => (
            "snapshot",
            vec!["mesh has an open cloth shell"],
            json!({}),
            plain("cloth.drop"),
        ),
        "hair.grow" => (
            "snapshot",
            vec![
                "mesh has faces with area",
                "total guides after Grow <= 1024",
            ],
            json!({
                "count": {"type": "int", "range": [1, 1024], "default": 256}
            }),
            example("hair.grow", json!({"count": 256})),
        ),
        "hair.stroke" => (
            "snapshot",
            vec!["hair has guides"],
            json!({
                "tool": {"type": "string", "enum": ["comb", "clump", "trim"]},
                "radius": {
                    "type": "float",
                    "unit": "m",
                    "range": [0.005, 1.0],
                    "default": 0.08
                },
                "strength": {"type": "float", "range": [0.0, 1.0], "default": 0.5},
                "falloff": {
                    "type": "string",
                    "enum": ["smooth", "sphere", "sharp", "linear", "constant"],
                    "default": "smooth"
                },
                "smooth": {"type": "bool", "default": false},
                "symmetry": {
                    "type": "object",
                    "properties": {
                        "x": {"type": "bool", "default": false},
                        "y": {"type": "bool", "default": false},
                        "z": {"type": "bool", "default": false}
                    },
                    "default": {"x": false, "y": false, "z": false}
                },
                "dabs": {
                    "type": "object[]",
                    "min_items": 1,
                    "items": {
                        "type": "object",
                        "required": ["point", "guide"],
                        "properties": {
                            "point": {"type": "vec3", "unit": "m"},
                            "drag": {
                                "type": "vec3",
                                "unit": "m",
                                "default": [0.0, 0.0, 0.0]
                            },
                            "guide": {"type": "int", "range": [0, 1023]}
                        }
                    }
                }
            }),
            example(
                "hair.stroke",
                json!({
                    "tool": "comb",
                    "radius": 0.2,
                    "strength": 0.8,
                    "falloff": "smooth",
                    "smooth": false,
                    "symmetry": {"x": false, "y": false, "z": false},
                    "dabs": [{
                        "point": [0.0, 1.0, 0.0],
                        "drag": [0.1, 0.0, 0.0],
                        "guide": 0
                    }]
                }),
            ),
        ),
        "hair.set" => (
            "snapshot",
            vec![],
            json!({
                "count": {
                    "type": "int",
                    "range": [1, 1024],
                    "description": "Optional extension; keeps the saved count when omitted"
                },
                "length": {
                    "type": "float",
                    "unit": "m",
                    "range": [0.01, 2.0],
                    "default": 0.2
                },
                "width": {
                    "type": "float",
                    "unit": "m",
                    "range": [0.002, 0.05],
                    "default": 0.008
                },
                "segments": {"type": "int", "range": [2, 8], "default": 5},
                "curl": {"type": "float", "range": [0.0, 1.0], "default": 0.0},
                "seed": {"type": "int", "range": [0_u64, 4294967295_u64], "default": 0},
                "color": {
                    "type": "string",
                    "pattern": "^#[0-9a-fA-F]{6}$",
                    "default": "#3b2a1e"
                },
                "roughness": {"type": "float", "range": [0.0, 1.0], "default": 0.6},
                "model": {
                    "type": "string",
                    "enum": ["strands", "patches", "fur", "leaves", "feathers"],
                    "default": "strands",
                    "description": "Procedural geometry type for newly grown hair: strands, patches, fur, leaves or feathers"
                },
                "stiffness": {
                    "type": "float",
                    "range": [0.0, 1.0],
                    "default": 1.0,
                    "description": "Bend resistance for newly grown hair; 0 droops, 1 stays straight"
                }
            }),
            example(
                "hair.set",
                json!({
                    "count": 256,
                    "length": 0.2,
                    "width": 0.008,
                    "segments": 5,
                    "curl": 0.0,
                    "seed": 0,
                    "color": "#3b2a1e",
                    "roughness": 0.6,
                    "model": "strands",
                    "stiffness": 1.0
                }),
            ),
        ),
        "hair.clear" => (
            "snapshot",
            vec!["hair has guides or transform keys"],
            json!({}),
            plain("hair.clear"),
        ),
        "hair.set_key" => (
            "snapshot",
            vec![],
            json!({
                "time": {"type": "float", "unit": "s", "range": [0.0, 600.0]},
                "translate": {
                    "type": "vec3",
                    "unit": "m",
                    "description": "Optional object-space translation in metres, added after rotation and scale; omitted keeps the value sampled at time, or zero when there are no keys"
                },
                "rotate": {
                    "type": "vec3",
                    "unit": "deg",
                    "description": "Optional Euler XYZ rotation in degrees around each guide root; omitted keeps the sampled rotation, or identity"
                },
                "scale": {
                    "type": "vec3",
                    "description": "Optional [x, y, z] scale around each guide root, or one positive number for uniform scale; roots stay fixed and leaves or strands grow from them; omitted keeps the sampled scale, or one"
                }
            }),
            example(
                "hair.set_key",
                json!({
                    "time": 0.0,
                    "translate": [0.0, 0.0, 0.0],
                    "rotate": [0.0, 0.0, 0.0],
                    "scale": [0.001, 0.001, 0.001]
                }),
            ),
        ),
        "hair.remove_key" => (
            "snapshot",
            vec!["a hair key exists within 0.05 s of time"],
            json!({
                "time": {"type": "float", "unit": "s", "range": [0.0, 600.0]}
            }),
            example("hair.remove_key", json!({"time": 0.0})),
        ),
        "hair.move_key" => (
            "snapshot",
            vec!["a hair key exists within 0.05 s of from"],
            json!({
                "from": {"type": "float", "unit": "s", "range": [0.0, 600.0], "description": "Current key time to find; the nearest key within 0.05 s moves"},
                "to": {"type": "float", "unit": "s", "range": [0.0, 600.0], "description": "New key time; a key already within 0.0001 s at this time is replaced"}
            }),
            example("hair.move_key", json!({"from": 0.0, "to": 0.5})),
        ),
        "hair.clear_keys" => (
            "snapshot",
            vec!["hair has transform keys"],
            json!({}),
            plain("hair.clear_keys"),
        ),
        "rig.auto_bone" => (
            "snapshot",
            vec!["mesh has vertices and measurable size"],
            json!({}),
            plain("rig.auto_bone"),
        ),
        "rig.add_bone" => (
            "snapshot",
            vec![
                "mesh has vertices",
                "a non-empty skeleton needs a parent bone",
            ],
            json!({
                "name": {"type": "string", "description": "Optional bone name; generated when omitted"},
                "parent": {"type": "int", "range": [0, 255], "description": "Optional parent bone index; needed after the root"},
                "head": {"type": "vec3", "unit": "m"},
                "tail": {"type": "vec3", "unit": "m"}
            }),
            example(
                "rig.add_bone",
                json!({"name": "root", "head": [0.0, 0.0, 0.0], "tail": [0.0, 1.0, 0.0]}),
            ),
        ),
        "rig.edit_bone" => (
            "snapshot",
            vec!["rig has a bone at the given index"],
            json!({
                "bone": {"type": "int", "range": [0, 255]},
                "name": {"type": "string", "description": "Optional new unique bone name"},
                "head": {"type": "vec3", "unit": "m", "description": "Optional new rest head"},
                "tail": {"type": "vec3", "unit": "m", "description": "Optional new rest tail"},
                "parent": {"type": "int", "range": [0, 255], "description": "Optional new parent bone index"},
                "connected": {"type": "bool", "default": false, "description": "Keep joined bone heads and tails attached while editing"},
                "part": {"type": "string", "enum": ["head", "tail", "whole"], "description": "Optional part moved by a connected edit; inferred when omitted"}
            }),
            example("rig.edit_bone", json!({"bone": 0, "tail": [0.0, 1.5, 0.0]})),
        ),
        "rig.remove_bone" => (
            "snapshot",
            vec!["rig has a bone at the given index"],
            json!({"bone": {"type": "int", "range": [0, 255]}}),
            example("rig.remove_bone", json!({"bone": 1})),
        ),
        "rig.set_key" => (
            "snapshot",
            vec!["rig has a bone at the given index"],
            json!({
                "bone": {"type": "int", "range": [0, 255]},
                "time": {"type": "float", "unit": "s", "range": [0.0, 600.0]},
                "position": {"type": "vec3", "unit": "m", "description": "Model-space head position; defaults to the current posed head"},
                "rotation": {"type": "vec3", "unit": "deg", "description": "Optional local Euler XYZ rotation in degrees; defaults to the current bone pose"},
                "scale": {"type": "vec3", "description": "Optional local scale as [x, y, z] or one number for uniform scale; components must be positive; defaults to the current bone pose scale"}
            }),
            example(
                "rig.set_key",
                json!({"bone": 0, "time": 0.0, "position": [0.0, 0.5, 0.0], "scale": [1.0, 1.0, 1.0]}),
            ),
        ),
        "rig.remove_key" => (
            "snapshot",
            vec![
                "rig has a bone at the given index",
                "a key exists near the time",
            ],
            json!({
                "bone": {"type": "int", "range": [0, 255]},
                "time": {"type": "float", "unit": "s", "range": [0.0, 600.0]}
            }),
            example("rig.remove_key", json!({"bone": 0, "time": 0.0})),
        ),
        "rig.move_key" => (
            "snapshot",
            vec![
                "rig has a bone at the given index",
                "a key exists within 0.05 s of `from`",
            ],
            json!({
                "bone": {"type": "int", "range": [0, 255]},
                "from": {"type": "float", "unit": "s", "range": [0.0, 600.0], "description": "Current key time to find; the nearest key within 0.05 s moves"},
                "to": {"type": "float", "unit": "s", "range": [0.0, 600.0], "description": "New key time; a key already within 0.0001 s at this time is replaced"},
                "time": {"type": "float", "unit": "s", "range": [0.0, 600.0], "description": "Optional time to evaluate the pose after retiming; defaults to `to`"}
            }),
            example(
                "rig.move_key",
                json!({"bone": 0, "from": 0.0, "to": 0.5, "time": 1.0}),
            ),
        ),
        "rig.clear_path" => (
            "snapshot",
            vec!["the bone, or any bone, has a keyed path"],
            json!({
                "bone": {"type": "int", "range": [0, 255], "description": "Optional bone; omit to clear all paths"},
                "time": {"type": "float", "unit": "s", "range": [0.0, 600.0], "default": 0.0, "description": "Optional time for re-evaluating remaining paths after a bone is cleared"}
            }),
            example("rig.clear_path", json!({"bone": 0, "time": 1.0})),
        ),
        "anim.add_preset" => (
            "snapshot",
            vec!["rig has at least one bone"],
            json!({
                "preset": {"type": "string", "enum": ["idle", "walk", "run", "talk", "wave"]},
                "time": {"type": "float", "unit": "s", "range": [0.0, 600.0], "default": 0.0, "description": "Optional time for posing the new paths after replacing the old ones"}
            }),
            example("anim.add_preset", json!({"preset": "walk", "time": 0.0})),
        ),
        "rig.evaluate" => (
            "snapshot",
            vec!["animation has keyed paths"],
            json!({"time": {"type": "float", "unit": "s", "range": [0.0, 600.0]}}),
            example("rig.evaluate", json!({"time": 0.5})),
        ),
        "rig.distance_weights" => (
            "snapshot",
            vec!["rig has bones", "mesh vertex count matches the rig"],
            json!({
                "power": {"type": "float", "range": [1.0, 8.0], "default": 4.0}
            }),
            example("rig.distance_weights", json!({"power": 4.0})),
        ),
        "rig.weight_paint" => (
            "snapshot",
            vec!["rig has valid weights", "dabs is non-empty"],
            json!({
                "bone": {"type": "int", "range": [0, 255]},
                "center": {
                    "type": "vec3",
                    "unit": "m",
                    "description": "Optional dab centre when no dabs list is given"
                },
                "radius": {
                    "type": "float",
                    "unit": "m",
                    "range": [0.001, 100.0],
                    "default": 0.15
                },
                "strength": {"type": "float", "range": [0.0, 1.0], "default": 0.5},
                "weight": {"type": "float", "range": [0.0, 1.0], "default": 1.0},
                "mode": {
                    "type": "string",
                    "enum": ["paint", "erase"],
                    "default": "paint"
                },
                "dabs": {
                    "type": "object[]",
                    "min_items": 1,
                    "items": {
                        "type": "object",
                        "required": ["center"],
                        "properties": {
                            "center": {"type": "vec3", "unit": "m"},
                            "radius": {
                                "type": "float",
                                "unit": "m",
                                "range": [0.001, 100.0],
                                "default": 0.15
                            },
                            "strength": {
                                "type": "float",
                                "range": [0.0, 1.0],
                                "default": 0.5
                            },
                            "weight": {
                                "type": "float",
                                "range": [0.0, 1.0],
                                "default": 1.0
                            },
                            "mode": {
                                "type": "string",
                                "enum": ["paint", "erase"],
                                "default": "paint"
                            }
                        }
                    }
                }
            }),
            example(
                "rig.weight_paint",
                json!({
                    "bone": 0,
                    "radius": 0.15,
                    "strength": 0.5,
                    "weight": 1.0,
                    "mode": "paint",
                    "dabs": [{"center": [0.0, 1.0, 0.0], "radius": 0.15, "strength": 0.5, "weight": 1.0, "mode": "paint"}]
                }),
            ),
        ),
        "rig.pose" => (
            "snapshot",
            vec!["rig has a bone at the given index"],
            json!({
                "bone": {"type": "int", "range": [0, 255]},
                "rotation": {
                    "type": "vec3",
                    "unit": "deg",
                    "description": "Optional local Euler XYZ rotation in degrees"
                },
                "translation": {
                    "type": "vec3",
                    "unit": "m",
                    "description": "Optional local translation in metres"
                },
                "scale": {
                    "type": "vec3",
                    "description": "Optional local scale as [x, y, z] or one number for uniform scale; components must be positive"
                }
            }),
            example(
                "rig.pose",
                json!({"bone": 0, "rotation": [0.0, 45.0, 0.0], "scale": [1.0, 1.0, 1.0]}),
            ),
        ),
        "rig.reset_pose" => ("snapshot", vec![], json!({}), plain("rig.reset_pose")),
        "camera.set_key" => (
            "snapshot",
            vec![],
            json!({
                "time": {"type": "float", "unit": "s", "range": [0.0, 600.0]},
                "target": {"type": "vec3", "unit": "m", "description": "Optional orbit target point; omitted keeps the camera value sampled at time, or the default camera when the track is empty"},
                "distance": {"type": "float", "unit": "m", "range": [0.2, 200.0], "description": "Optional orbit distance from target in metres (the zoom); omitted keeps the sampled value"},
                "yaw": {"type": "float", "unit": "rad", "description": "Optional orbit yaw around +Y in radians; omitted keeps the sampled value"},
                "pitch": {"type": "float", "unit": "rad", "range": [-1.55, 1.55], "description": "Optional orbit pitch above the horizon in radians; omitted keeps the sampled value"}
            }),
            example(
                "camera.set_key",
                json!({
                    "time": 0.0,
                    "target": [0.0, 0.0, 0.0],
                    "distance": 3.0,
                    "yaw": 0.7,
                    "pitch": 0.5
                }),
            ),
        ),
        "camera.remove_key" => (
            "snapshot",
            vec!["camera has a key within 0.05 s of time"],
            json!({
                "time": {"type": "float", "unit": "s", "range": [0.0, 600.0]}
            }),
            example("camera.remove_key", json!({"time": 0.0})),
        ),
        "camera.clear" => (
            "snapshot",
            vec!["camera has keys"],
            json!({}),
            plain("camera.clear"),
        ),
        "part.set_key" => (
            "snapshot",
            vec!["part index is in range, or the selection touches at least one mesh part"],
            json!({
                "part": {"type": "int", "range": [0, 65535], "description": "Optional connected mesh part index; when omitted, every part touched by the selection gets the key. Parts are numbered from 0 by lowest face index in each edge-connected island"},
                "time": {"type": "float", "unit": "s", "range": [0.0, 600.0]},
                "visible": {"type": "bool", "description": "True shows the part from this key onward; false hides it"}
            }),
            example(
                "part.set_key",
                json!({"part": 1, "time": 0.0, "visible": false}),
            ),
        ),
        "part.remove_key" => (
            "snapshot",
            vec!["a visibility key exists within 0.05 s of time for each target part"],
            json!({
                "part": {"type": "int", "range": [0, 65535], "description": "Optional connected mesh part index; when omitted, every part touched by the selection is used"},
                "time": {"type": "float", "unit": "s", "range": [0.0, 600.0]}
            }),
            example("part.remove_key", json!({"part": 1, "time": 0.0})),
        ),
        "part.clear" => (
            "snapshot",
            vec!["at least one part visibility key exists"],
            json!({
                "part": {"type": "int", "range": [0, 65535], "description": "Optional connected mesh part index; omit to clear all part visibility keys"}
            }),
            example("part.clear", json!({"part": 1})),
        ),
        "marker.set" => (
            "snapshot",
            vec![],
            json!({
                "name": {"type": "string", "description": "Marker name after trimming surrounding spaces; 1..=64 characters. Setting an existing name moves that marker"},
                "time": {"type": "float", "unit": "s", "range": [0.0, 600.0]}
            }),
            example("marker.set", json!({"name": "Start", "time": 0.0})),
        ),
        "marker.remove" => (
            "snapshot",
            vec!["a marker exists by name, or within 0.05 s of time when name is omitted"],
            json!({
                "name": {"type": "string", "description": "Optional marker name to remove"},
                "time": {"type": "float", "unit": "s", "range": [0.0, 600.0], "description": "Optional time in seconds; with name the marker must be within 0.05 s of it, and without name the nearest marker within 0.05 s is removed"}
            }),
            example("marker.remove", json!({"name": "Start"})),
        ),
        "marker.clear" => (
            "snapshot",
            vec!["at least one timeline marker exists"],
            json!({}),
            plain("marker.clear"),
        ),
        "sculpt.stroke" => (
            "snapshot",
            vec!["mesh has geometry", "dabs is non-empty"],
            json!({
                "brush": {
                    "type": "string",
                    "enum": ["draw", "grab", "smooth", "flatten", "pinch", "crease"]
                },
                "radius": {
                    "type": "float",
                    "unit": "m",
                    "range": [0.02, 2.0],
                    "default": 0.25
                },
                "strength": {"type": "float", "range": [0.0, 1.0], "default": 0.5},
                "falloff": {
                    "type": "string",
                    "enum": ["smooth", "sphere", "sharp", "linear", "constant"],
                    "default": "smooth"
                },
                "symmetry": {
                    "type": "object",
                    "properties": {
                        "x": {"type": "bool", "default": false},
                        "y": {"type": "bool", "default": false},
                        "z": {"type": "bool", "default": false}
                    },
                    "default": {"x": false, "y": false, "z": false}
                },
                "invert": {"type": "bool", "default": false},
                "dabs": {
                    "type": "object[]",
                    "min_items": 1,
                    "items": {
                        "type": "object",
                        "required": ["point"],
                        "properties": {
                            "point": {"type": "vec3", "unit": "m"},
                            "drag": {
                                "type": "vec3",
                                "unit": "m",
                                "default": [0.0, 0.0, 0.0]
                            },
                            "pressure": {
                                "type": "float",
                                "range": [0.0, 1.0],
                                "default": 1.0
                            }
                        }
                    }
                }
            }),
            example(
                "sculpt.stroke",
                json!({
                    "brush": "draw",
                    "radius": 0.25,
                    "strength": 0.5,
                    "falloff": "smooth",
                    "symmetry": {"x": false, "y": false, "z": false},
                    "invert": false,
                    "dabs": [{
                        "point": [0.5, 0.5, 0.5],
                        "drag": [0.0, 0.0, 0.0],
                        "pressure": 1.0
                    }]
                }),
            ),
        ),
        "sculpt.mask" => (
            "snapshot",
            vec![
                "mesh has geometry",
                "dabs is non-empty unless clear is true",
            ],
            json!({
                "clear": {"type": "bool", "default": false},
                "mode": {
                    "type": "string",
                    "enum": ["paint", "erase"],
                    "default": "paint"
                },
                "radius": {
                    "type": "float",
                    "unit": "m",
                    "range": [0.02, 2.0],
                    "default": 0.25
                },
                "strength": {"type": "float", "range": [0.0, 1.0], "default": 0.5},
                "falloff": {
                    "type": "string",
                    "enum": ["smooth", "sphere", "sharp", "linear", "constant"],
                    "default": "smooth"
                },
                "symmetry": {
                    "type": "object",
                    "properties": {
                        "x": {"type": "bool", "default": false},
                        "y": {"type": "bool", "default": false},
                        "z": {"type": "bool", "default": false}
                    },
                    "default": {"x": false, "y": false, "z": false}
                },
                "dabs": {
                    "type": "object[]",
                    "min_items": 0,
                    "items": {
                        "type": "object",
                        "required": ["point"],
                        "properties": {
                            "point": {"type": "vec3", "unit": "m"},
                            "drag": {
                                "type": "vec3",
                                "unit": "m",
                                "default": [0.0, 0.0, 0.0]
                            },
                            "pressure": {
                                "type": "float",
                                "range": [0.0, 1.0],
                                "default": 1.0
                            }
                        }
                    }
                }
            }),
            example(
                "sculpt.mask",
                json!({
                    "clear": false,
                    "mode": "paint",
                    "radius": 0.25,
                    "strength": 0.5,
                    "falloff": "smooth",
                    "symmetry": {"x": false, "y": false, "z": false},
                    "dabs": [{
                        "point": [0.5, 0.5, 0.5],
                        "drag": [0.0, 0.0, 0.0],
                        "pressure": 1.0
                    }]
                }),
            ),
        ),
        "paint.mode" => (
            "snapshot",
            vec![],
            json!({
                "mode": {
                    "type": "string",
                    "enum": ["pixel", "vector"],
                    "description": "Paint mode; cannot change while any pixel texel or vector shape exists"
                }
            }),
            example("paint.mode", json!({"mode": "vector"})),
        ),
        "paint.unwrap" => (
            "snapshot",
            vec!["mesh has faces"],
            json!({
                "resolution": {
                    "type": "int",
                    "range": [64, 2048],
                    "default": 1024,
                    "description": "preview texture side in pixels; 1024 default, 2048 maximum"
                },
                "mode": {
                    "type": "string",
                    "enum": ["pixel", "vector"],
                    "description": "Optional paint mode; defaults to the saved mode, or pixel when unset"
                }
            }),
            example("paint.unwrap", json!({"resolution": 1024})),
        ),
        "paint.set" => (
            "snapshot",
            vec!["paint is unwrapped"],
            json!({
                "channel": {
                    "type": "string",
                    "enum": ["base", "roughness", "metalness", "height", "occlusion", "emissive"],
                    "default": "base"
                },
                "layer": {"type": "int", "range": [0, 2], "default": 0},
                "name": {"type": "string", "description": "Optional layer name, 1 to 64 characters"},
                "blend": {
                    "type": "string",
                    "enum": ["normal", "multiply", "add", "overlay", "erase"],
                    "description": "Optional blend mode"
                },
                "opacity": {
                    "type": "float",
                    "range": [0.0, 1.0],
                    "description": "Optional layer opacity"
                }
            }),
            example(
                "paint.set",
                json!({
                    "channel": "base",
                    "layer": 0,
                    "name": "Base",
                    "blend": "normal",
                    "opacity": 1.0
                }),
            ),
        ),
        "paint.stroke" => (
            "snapshot",
            vec!["paint is unwrapped", "dabs is non-empty"],
            json!({
                "channel": {
                    "type": "string",
                    "enum": ["base", "roughness", "metalness", "height", "occlusion", "emissive"],
                    "default": "base"
                },
                "layer": {"type": "int", "range": [0, 2], "default": 0},
                "color": {
                    "type": "string",
                    "pattern": "^#[0-9a-fA-F]{6}$",
                    "default": "#ced7e5",
                    "description": "sRGB colour for the base and emissive channels; scalar channels ignore it"
                },
                "value": {
                    "type": "float",
                    "range": [0.0, 1.0],
                    "default": 1.0,
                    "description": "Scalar value for roughness, metalness, height and occlusion; colour channels ignore it"
                },
                "radius": {"type": "float", "range": [0.001, 0.5], "default": 0.05},
                "hardness": {"type": "float", "range": [0.0, 1.0], "default": 0.5},
                "flow": {"type": "float", "range": [0.0, 1.0], "default": 1.0},
                "opacity": {"type": "float", "range": [0.0, 1.0], "default": 1.0},
                "erase": {"type": "bool", "default": false},
                "invert": {"type": "bool", "default": false},
                "dabs": {
                    "type": "object[]",
                    "min_items": 1,
                    "items": {
                        "type": "object",
                        "required": ["uv"],
                        "properties": {
                            "uv": {"type": "vec2", "description": "UV point in 0..=1"},
                            "pressure": {
                                "type": "float",
                                "range": [0.0, 1.0],
                                "default": 1.0
                            }
                        }
                    }
                }
            }),
            example(
                "paint.stroke",
                json!({
                    "channel": "base",
                    "layer": 0,
                    "color": "#ced7e5",
                    "value": 1.0,
                    "radius": 0.05,
                    "hardness": 0.5,
                    "flow": 1.0,
                    "opacity": 1.0,
                    "erase": false,
                    "invert": false,
                    "dabs": [{"uv": [0.5, 0.5], "pressure": 1.0}]
                }),
            ),
        ),
        "paint.fill" => (
            "snapshot",
            vec!["paint is unwrapped"],
            json!({
                "channel": {
                    "type": "string",
                    "enum": ["base", "roughness", "metalness", "height", "occlusion", "emissive"],
                    "default": "base"
                },
                "layer": {"type": "int", "range": [0, 2], "default": 0},
                "color": {
                    "type": "string",
                    "pattern": "^#[0-9a-fA-F]{6}$",
                    "default": "#ced7e5",
                    "description": "sRGB colour for the base and emissive channels; scalar channels ignore it"
                },
                "value": {
                    "type": "float",
                    "range": [0.0, 1.0],
                    "default": 1.0,
                    "description": "Scalar value for roughness, metalness, height and occlusion; colour channels ignore it"
                },
                "erase": {"type": "bool", "default": false},
                "invert": {"type": "bool", "default": false},
                "uv": {"type": "vec2", "description": "Optional UV point; omit to fill every UV island"}
            }),
            example(
                "paint.fill",
                json!({
                    "channel": "base",
                    "layer": 0,
                    "color": "#ced7e5",
                    "value": 1.0,
                    "erase": false,
                    "invert": false,
                    "uv": [0.5, 0.5]
                }),
            ),
        ),
        "paint.shape.add" => (
            "snapshot",
            vec!["Vector paint is unwrapped", "shapes is non-empty"],
            json!({
                "channel": {
                    "type": "string",
                    "enum": ["base", "roughness", "metalness", "height", "occlusion", "emissive"],
                    "default": "base"
                },
                "layer": {"type": "int", "range": [0, 2], "default": 0},
                "shapes": {
                    "type": "object[]",
                    "min_items": 1,
                    "items": {
                        "type": "object",
                        "description": "Shape input without id: kind, geometry, fill and optional opacity (default 1.0)"
                    }
                }
            }),
            example(
                "paint.shape.add",
                json!({
                    "channel": "base",
                    "layer": 0,
                    "shapes": [{
                        "kind": "circle",
                        "center": [0.5, 0.5],
                        "radius": 0.2,
                        "fill": {"type": "solid", "color": "#e8c547"},
                        "opacity": 1.0
                    }]
                }),
            ),
        ),
        "paint.shape.update" => (
            "snapshot",
            vec!["Vector paint is unwrapped"],
            json!({
                "id": {"type": "int", "description": "Shape id to replace"},
                "shape": {
                    "type": "object",
                    "description": "Shape input without id: kind, geometry, fill and optional opacity"
                }
            }),
            example(
                "paint.shape.update",
                json!({
                    "id": 1,
                    "shape": {
                        "kind": "circle",
                        "center": [0.5, 0.5],
                        "radius": 0.2,
                        "fill": {"type": "solid", "color": "#e8c547"}
                    }
                }),
            ),
        ),
        "paint.shape.remove" => (
            "snapshot",
            vec!["Vector paint is unwrapped"],
            json!({"id": {"type": "int", "description": "Shape id to delete"}}),
            example("paint.shape.remove", json!({"id": 1})),
        ),
        "paint.shape.pick" => (
            "none",
            vec!["Vector paint is unwrapped"],
            json!({
                "uv": {"type": "vec2", "description": "UV point in 0..=1"},
                "channel": {
                    "type": "string",
                    "enum": ["base", "roughness", "metalness", "height", "occlusion", "emissive"],
                    "default": "base"
                },
                "layer": {"type": "int", "range": [0, 2], "default": 0}
            }),
            example(
                "paint.shape.pick",
                json!({"uv": [0.5, 0.5], "channel": "base", "layer": 0}),
            ),
        ),
        "paint.clear" => (
            "snapshot",
            vec!["paint is unwrapped"],
            json!({
                "channel": {
                    "type": "string",
                    "enum": ["base", "roughness", "metalness", "height", "occlusion", "emissive"],
                    "description": "Optional channel; omit to clear every layer"
                },
                "layer": {"type": "int", "range": [0, 2], "default": 0}
            }),
            example("paint.clear", json!({"channel": "base", "layer": 0})),
        ),
        "paint.mirror" => (
            "snapshot",
            vec!["paint is unwrapped"],
            json!({
                "channel": {
                    "type": "string",
                    "enum": ["base", "roughness", "metalness", "height", "occlusion", "emissive"],
                    "default": "base"
                },
                "layer": {"type": "int", "range": [0, 2], "default": 0},
                "axis": {
                    "type": "string",
                    "enum": ["u", "v"],
                    "default": "u"
                }
            }),
            example(
                "paint.mirror",
                json!({"channel": "base", "layer": 0, "axis": "u"}),
            ),
        ),
        "select.all" => (
            "none",
            vec![],
            json!({
                "mode": {
                    "type": "string",
                    "enum": ["vert", "edge", "face", "object"],
                    "default": "face"
                }
            }),
            example("select.all", json!({"mode": "face"})),
        ),
        "select.none" => ("none", vec![], json!({}), plain("select.none")),
        "select.faces" => (
            "none",
            vec!["mesh has faces"],
            json!({
                "by": {
                    "type": "string",
                    "enum": ["normal", "index"],
                    "default": "normal"
                },
                "axis": {
                    "type": "string",
                    "enum": ["+X", "-X", "+Y", "-Y", "+Z", "-Z"],
                    "default": "+Y",
                    "description": "Normal direction; used when by is normal"
                },
                "tolerance_deg": {
                    "type": "float",
                    "unit": "deg",
                    "range": [0.0, 90.0],
                    "default": 10.0,
                    "description": "Largest angle between a face normal and axis; used when by is normal"
                },
                "indices": {
                    "type": "int[]",
                    "min_items": 1,
                    "description": "Optional; face indices used when by is index"
                },
                "extend": {"type": "bool", "default": false}
            }),
            example(
                "select.faces",
                json!({"by": "normal", "axis": "+Y", "tolerance_deg": 10.0, "extend": false}),
            ),
        ),
        "select.invert" => ("none", vec![], json!({}), plain("select.invert")),
        "select.grow" => ("none", vec![], json!({}), plain("select.grow")),
        "select.shrink" => ("none", vec![], json!({}), plain("select.shrink")),
        "select.linked" => (
            "none",
            vec!["selection has faces"],
            json!({}),
            plain("select.linked"),
        ),
        "select.loop" => (
            "none",
            vec!["selection has edges"],
            json!({}),
            plain("select.loop"),
        ),
        "select.ring" => (
            "none",
            vec!["selection has edges"],
            json!({}),
            plain("select.ring"),
        ),
        "io.save" => (
            "none",
            vec![],
            json!({"path": {"type": "string"}}),
            example("io.save", json!({"path": "/tmp/simp-example.simp"})),
        ),
        "io.load" => (
            "snapshot",
            vec![],
            json!({"path": {"type": "string"}}),
            example("io.load", json!({"path": "/tmp/simp-example.simp"})),
        ),
        "io.import_glb" => (
            "snapshot",
            vec![],
            json!({"path": {"type": "string"}}),
            example("io.import_glb", json!({"path": "/tmp/simp-example.glb"})),
        ),
        "io.export" => (
            "none",
            vec![],
            json!({
                "path": {"type": "string"},
                "format": {
                    "type": "string",
                    "enum": ["glb", "obj"],
                    "default": "glb"
                },
                "bake_resolution": {
                    "type": "int",
                    "range": [64, 8192],
                    "description": "Optional Vector paint bake side in pixels; defaults to the preview resolution and is refused without unwrapped Vector paint"
                },
                "confirm_loss": {
                    "type": "bool",
                    "default": false,
                    "description": "Confirm the export when the loss preflight lists lost features; without it the export fails and lists them. Optional."
                }
            }),
            example(
                "io.export",
                json!({
                    "path": "/tmp/simp-example.glb",
                    "format": "glb",
                    "confirm_loss": true
                }),
            ),
        ),
        "io.export_vector_uvs" => (
            "none",
            vec!["Vector paint is unwrapped"],
            json!({
                "path": {"type": "string"},
                "confirm_loss": {
                    "type": "bool",
                    "default": false,
                    "description": "Confirm the export when the loss preflight lists lost features; without it the export fails and lists them. Optional."
                }
            }),
            example(
                "io.export_vector_uvs",
                json!({
                    "path": "/tmp/simp-vector-uvs",
                    "confirm_loss": true
                }),
            ),
        ),
        "io.export_impostor" => (
            "none",
            vec![],
            json!({
                "path": {"type": "string"},
                "views": {
                    "type": "string",
                    "default": "8x4",
                    "description": "views as AXxEL, 4..16 x 2..8"
                },
                "cell": {"type": "int", "range": [128, 512], "default": 256},
                "coverage": {
                    "type": "string",
                    "enum": ["hemi", "full"],
                    "default": "hemi"
                },
                "shader": {
                    "type": "string",
                    "enum": ["bevy", "wgsl"],
                    "default": "bevy",
                    "description": "primary shader in impostor.json: bevy (alias wesl) or wgsl; both shader files always ship"
                },
                "confirm_loss": {
                    "type": "bool",
                    "default": false,
                    "description": "Confirm the export when the loss preflight lists lost features; without it the export fails and lists them. Optional."
                }
            }),
            example(
                "io.export_impostor",
                json!({
                    "path": "/tmp/simp-card",
                    "views": "8x4",
                    "cell": 256,
                    "coverage": "hemi",
                    "shader": "bevy",
                    "confirm_loss": true
                }),
            ),
        ),
        "edit.undo" => (
            "none",
            vec!["history has a previous step"],
            json!({}),
            plain("edit.undo"),
        ),
        "edit.redo" => (
            "none",
            vec!["history has a next step"],
            json!({}),
            plain("edit.redo"),
        ),
        _ => return None,
    };
    Some(CommandMeta {
        undo,
        preconditions,
        params,
        example,
    })
}

/// True when the command schema lists `name` as a boolean parameter. The CLI
/// uses this to tell a bare boolean flag from an option whose value is the
/// literal text `--json`.
pub fn param_is_bool(id: &str, name: &str) -> bool {
    let Some(meta) = metadata(id) else {
        return false;
    };
    meta.params
        .get(name)
        .and_then(|schema| schema.get("type"))
        .and_then(Value::as_str)
        == Some("bool")
}

/// One `TOOLS.json` entry for `id`, or `None` if the command has no entry.
pub fn command_entry(id: &str) -> Option<Value> {
    let cmd = command(id)?;
    let meta = metadata(id)?;
    Some(json!({
        "id": cmd.id,
        "title": cmd.summary,
        "undo": meta.undo,
        "preconditions": meta.preconditions,
        "params": meta.params,
        "example": meta.example,
    }))
}

/// Integration status published in `TOOLS.json` and `MANUAL.md`.
pub fn interfaces_json() -> Value {
    json!({
        "cli": {
            "name": "SIMP CLI",
            "status": "supported",
            "note": CLI_NOTE
        },
        "plugin": {
            "name": PLUGIN_NAME,
            "status": PLUGIN_STATUS,
            "preferred": true,
            "note": PLUGIN_NOTE
        },
        "mcp": {
            "name": "MCP",
            "status": MCP_STATUS,
            "supported": true,
            "note": MCP_NOTE
        }
    })
}

/// The complete `TOOLS.json` value, in command registry order.
pub fn tools_json_value() -> Value {
    let commands: Vec<Value> = COMMANDS
        .iter()
        .map(|cmd| {
            command_entry(cmd.id).unwrap_or_else(|| panic!("missing docs metadata for {}", cmd.id))
        })
        .collect();
    json!({
        "version": TOOLS_VERSION,
        "interfaces": interfaces_json(),
        "commands": commands,
    })
}

/// Pretty `TOOLS.json` text with a trailing newline.
pub fn tools_json() -> String {
    format!(
        "{}\n",
        serde_json::to_string_pretty(&tools_json_value()).expect("TOOLS.json serializes")
    )
}

fn shell_arg(value: &Value) -> String {
    match value {
        Value::String(text) => format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"")),
        Value::Bool(_) | Value::Number(_) => value.to_string(),
        _ => format!("'{}'", value.to_string().replace('\'', "'\\''")),
    }
}

fn cli_line(id: &str, example: &Value) -> String {
    let mut line = format!("simp cmd {id}");
    let nested = example.get("params").and_then(Value::as_object);
    let params = nested.or_else(|| example.as_object());
    if let Some(params) = params {
        for (key, value) in params {
            if nested.is_none() && key == "id" {
                continue;
            }
            line.push_str(&format!(" --{key} {}", shell_arg(value)));
        }
    }
    line
}

fn param_line(name: &str, spec: &Value) -> String {
    let mut parts = Vec::new();
    if let Some(kind) = spec.get("type").and_then(Value::as_str) {
        parts.push(format!("type `{kind}`"));
    }
    if let Some(values) = spec.get("enum").and_then(Value::as_array) {
        let list = values
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        parts.push(format!("one of {list}"));
    }
    if let Some(default) = spec.get("default") {
        parts.push(format!("default `{default}`"));
    }
    if let Some(unit) = spec.get("unit").and_then(Value::as_str) {
        parts.push(format!("unit `{unit}`"));
    }
    if let Some(range) = spec.get("range").and_then(Value::as_array)
        && range.len() == 2
    {
        parts.push(format!("range `{}..={}`", range[0], range[1]));
    }
    if let Some(min_items) = spec.get("min_items") {
        parts.push(format!("min items {min_items}"));
    }
    if let Some(pattern) = spec.get("pattern").and_then(Value::as_str) {
        parts.push(format!("pattern `{pattern}`"));
    }
    if let Some(properties) = spec.get("properties").and_then(Value::as_object) {
        let names = properties
            .keys()
            .map(|key| format!("`{key}`"))
            .collect::<Vec<_>>()
            .join(", ");
        parts.push(format!("properties {names}"));
    }
    if let Some(description) = spec.get("description").and_then(Value::as_str) {
        parts.push(description.to_string());
    }
    format!("  - `{name}`: {}", parts.join("; "))
}

/// Append one wrapped top-level markdown bullet with a two-space continuation.
fn push_manual_bullet(out: &mut String, text: &str) {
    fn words(text: &str) -> Vec<String> {
        let mut words: Vec<String> = Vec::new();
        for part in text.split_whitespace() {
            let inside_code = words
                .last()
                .is_some_and(|last| last.matches('`').count() % 2 == 1);
            if inside_code {
                if let Some(last) = words.last_mut() {
                    last.push(' ');
                    last.push_str(part);
                }
            } else {
                words.push(part.to_string());
            }
        }
        words
    }
    let mut line = String::from("- ");
    for word in words(text) {
        let needed = line.chars().count() + 1 + word.chars().count();
        if needed > 78 && line.chars().count() > 2 {
            out.push_str(line.trim_end());
            out.push('\n');
            line.clear();
            line.push_str("  ");
        }
        if !line.ends_with(' ') {
            line.push(' ');
        }
        line.push_str(&word);
    }
    out.push_str(line.trim_end());
    out.push('\n');
}

/// Generated `MANUAL.md` text for every command in the registry.
pub fn manual_md() -> String {
    let mut out = String::new();
    out.push_str("# SIMP command manual\n\n");
    out.push_str("Generated from `simp_tools::COMMANDS` by `simp docs --out docs/ai`.\n");
    out.push_str("Do not edit this file by hand; change the command registry or\n");
    out.push_str("`crates/simp-tools/src/docs.rs` and regenerate it.\n\n");
    out.push_str("## Agent interfaces\n\n");
    out.push_str("- The command registry is the stable interface. The CLI, the SIMP\n  plugin and MCP call the same command ids and params.\n");
    push_manual_bullet(
        &mut out,
        &format!("{PLUGIN_NAME}: preferred; {PLUGIN_STATUS}. {PLUGIN_NOTE}"),
    );
    push_manual_bullet(&mut out, MCP_NOTE);
    push_manual_bullet(&mut out, CLI_NOTE);
    out.push('\n');
    out.push_str("## Concepts and coordinates\n\n");
    out.push_str("- Units are metres (m), angles are degrees. Y is up, +X is right\n  and +Z is the front.\n");
    out.push_str("- Meshes are half-edge polygon meshes. Faces stay planar, objects stay\n  closed and manifold, and quads are preferred. Vertex positions and normals\n  are finite; `validate::check` reports counts and topology problems.\n");
    out.push_str("- Every command takes one JSON object of params. Unknown fields and\n  bad values are refused; a refused command leaves the mesh, selection, hair,\n  history and last command unchanged.\n");
    out.push_str("- All geometry and hair changes go through the same command registry\n  that the GUI uses. One command or stroke is one undo step.\n");
    out.push_str("- The first-run start screen offers the same six base shapes as the\n  Model shelf (cube, plane, cylinder, cone, icosphere, quadsphere) plus\n  Generate… and Import. Generate… or the panel's Generate button shows only\n  the Generator section; N, a mode change or choosing another tool restores\n  the full right panel. The Settings menu holds the selection-button\n  icon-only option, tool shortcuts, and About links to Ko-fi, GitHub and\n  Freebuff (\"Made with Freebuff\").\n");
    out.push_str("- Cloth and Hair are Model tools after the rail separator with shortcuts\n  C and H. Their options live in the bottom shelf: clicking a shape in the\n  viewport selects its piece and makes cloth or grows hair with those\n  settings, while selected shapes can still use the shelf buttons. Default\n  Model shortcuts: Select A, Move G, Size S, Rotate R, Draw D, Slice X,\n  Push/Pull P, Extrude E, Inset I, Bevel B, Loop cut L, Cloth C, Hair H.\n  Delete uses the fixed Del key and is not rebindable. Settings from older\n  versions receive the new Model defaults while keeping custom keys.\n\n");
    out.push_str("## Selection model\n\n");
    out.push_str("- `select.all` chooses a mode: `vert`, `edge`, `face` (default) or\n  `object`. Other select commands grow, shrink, invert, clear, or expand a\n  linked/loop/ring selection in the current mode. `select.faces` selects\n  faces by world normal axis (`by: \"normal\"`, `axis` +X..-Z,\n  `tolerance_deg` 0..=90, default 10) or by exact face index\n  (`by: \"index\"`, `indices`); `extend: true` adds to the current face\n  selection. In the app, the Object,\n  Vertex, Edge and Face shelf buttons convert the current selection:\n  faces become their edges or corners, edges become touching faces or end\n  corners, corners become touching faces, and Object expands to whole pieces.\n  Adding an object from the Model shelf, the Generator panel or the first-run\n  start screen switches the app's Selection Mode to Object.\n");
    out.push_str("- Mesh edit commands act on the current selection unless a command\n  says otherwise. `hair.grow` uses selected faces, or every face when no face\n  is selected. Whole-object Move/Size/Rotate (`mesh.transform`) also moves\n  hair only when the selection covers every mesh vertex.\n");
    out.push_str("- Partial mesh edits leave hair fixed; re-grow or trim after a large\n  surface change.\n\n");
    out.push_str("## Mesh edit semantics\n\n");
    out.push_str("- `mesh.add_primitive` replaces the whole mesh and clears the\n  selection. `size` is the cube edge length, plane side length on X and Z,\n  cylinder or cone height (base radius is half of `size`), or sphere diameter.\n  Cube, icosphere and quadsphere are centred on the origin and span\n  `-size/2..size/2` on Y; the plane lies at y = 0 facing +Y; cylinder and cone\n  stand on y = 0 around the Y axis with their base centre at the origin. All\n  are centred on X and Z. To ground a cube or sphere, select it with\n  `select.all` and move it up by `size/2` with `mesh.transform`.\n");
    out.push_str("- `mesh.append_primitive` keeps the current mesh and adds a primitive.\n  Without `translate`, a non-empty mesh places the new shape to the right\n  (+X) of the existing bounds with a gap of 0.05 m (or 10% of `size` when\n  larger) and moves the new shape so its lowest point is at y = 0; an empty\n  mesh uses the normal primitive origin placement. With `translate: [x, y, z]`,\n  the new shape moves by those metres from its normal origin placement.\n  `size` must be greater than 0. The new faces become the selection, so\n  `mesh.transform` moves, rotates or scales only that part. Existing\n  vertices, hair, sculpt mask, paint and rig stay valid: new faces get free\n  UV cells and new vertices follow the root bone when a rig exists. One\n  undo step adds the part. Use it for multi-part props such as a chair with\n  separate legs, seat and back.\n");
    out.push_str("- `mesh.auto_mesh` merges the pieces touched by the selected faces\n  into one connected shape and leaves unselected pieces unchanged.\n  `bridge_distance` is the largest surface gap in metres between facing\n  faces of two pieces that a bridge may span (0.001..=10, default 0.25);\n  each bridge cuts a small opening into a facing face on each side and joins\n  the openings with quads where the loops line up and triangles where they\n  do not, choosing the closest facing pair within the bridge distance. If\n  no facing pair is close enough, the closest pair of faces within the\n  bridge distance is bridged instead. Touching pieces get a small recessed\n  opening so the bridge has positive length. A larger gap is refused.\n  `smooth` (default true) Taubin smooths the new bridge joint vertices for\n  `smooth_iterations` passes (1..=8, default 2). `poly` is `quads` (default;\n  keep quads where they stay planar and split bent quads and n-gons into\n  triangles) or `tris` (triangulate every face of the merged shape). One\n  undo step merges the pieces; the merged shape becomes the selection in\n  Object mode and surface curves must be baked first. In the app, adding an\n  object from the Model shelf, the Generator panel or the first-run start\n  screen switches the Selection Mode to Object. When two or more separate pieces\n  are selected, right-clicking the viewport offers Auto-mesh; its dialog\n  opens with a live preview, bridge distance, Smooth joins, smoothing\n  iterations and Tris/Quads poly type controls. Apply merges the objects as\n  one undo step; Cancel or Escape closes it unchanged.\n");
    out.push_str("- `mesh.draw` takes world points in metres. `line`: start and end (a\n  two-point line needs `close: false`; closed paths need at least three\n  points); `rect`: two opposite corners; `circle`: centre and one rim point;\n  `arc`: centre, start and end; `bezier`: exactly four points (start, two\n  handles and end); `polyline`: points in order. `rect`, `circle`, `arc` and `bezier` points\n  must lie on the plane through `plane_origin` with `plane_normal`; `line`\n  and `polyline` do not check points against that plane, but `plane_normal`\n  must still be non-zero. `segments` sets circle sides, arc steps or Bezier\n  steps; a Bezier curve becomes that many straight mesh edges (3 to 64,\n  default 8). `close` joins the last point to the first for `line`, `polyline`\n  and `bezier` (default true); a closed Bezier adds one straight edge from\n  its end to its start. A closed shape leaves the new faces inside it\n  selected; an open line, arc or Bezier leaves the new faces it cut selected.\n  `separate: true` gives each side of a seam that runs around the body its\n  own copy, so the parts come apart.\n");
    out.push_str(&format!(
        "- `surface.curve.add` stores a cubic Bezier curve on one face in\n  face-local coordinates without changing mesh topology. `points` has\n  exactly four `[u, v]` control points (start, two handles and end). The\n  frame origin is the face centroid, `u` runs along the face's first edge\n  and `v` is the face normal cross `u`; the sampled curve must stay inside\n  that face. `closed` joins the end to the start with a straight edge.\n  Each curve carries its own `color` (`#rrggbb`, default `#ff3746` red) and\n  `width` (0..=1024 px, default 4 px); `surface.curve.add` accepts optional\n  `color` and `width`, and `surface.curve.set_style` changes one curve's own\n  colour and width by `id`, keeping omitted fields.\n  `surface.curve.remove` removes one curve by `id`. `surface.curve.bake`\n  splits every face along its surface curves into straight mesh edges ({}\n  segments per curve), clears all surface curves and their style keys and leaves the faces made\n  by the last split selected. Baking is one undo step; undo restores the\n  old mesh and the curves. If any curve cannot be baked, nothing changes.\n  Open curves that end inside their face get one straight edge from each\n  end to the nearest face border point. Curves save in the optional\n  `surface_curves` field, keeping curve ids. While any surface curve\n  exists, `mesh.push_pull` and `mesh.bevel` refuse and ask to bake the\n  curves first, and run again after baking; other in-place edits that\n  change face or vertex counts or invalidate a curve also refuse, while\n  `mesh.append_primitive` and `mesh.generate` append new faces and keep\n  existing curves. In the app, Draw > Bezier stores a curve on the clicked\n  face without splitting it, Select clicks a front-facing curve to pick\n  it, Delete removes the picked curve, curves draw over the viewport in\n  Model and Animate mode (following the posed mesh in Animate mode), and\n  the Model shelf shows Bake curves while curves exist. Picking a curve\n  also shows width and colour controls in the Model shelf for that curve's\n  own style; a width drag or colour picker session commits one\n  `surface.curve.set_style` undo step, and the picked curve previews its own\n  colour and width with white endpoint handles in Model mode. In Animate mode, without style keys, the viewport previews each curve's own colour and width; the shelf shows curve visible, opacity, colour and width fields with Set Curve Key, Remove Curve Key and Clear Curve Keys while curves exist; editing a field previews the document-wide style and pauses playback, and Set Curve Key stores all four values at the playhead. `surface.curve.set_key`\n  stores one document-wide style key for every surface curve at `time`\n  (0..=600 s): optional `visible`, `opacity` 0..=1, `color` `#rrggbb` and\n  `width` 0..=1024 px; omitted fields keep the style sampled at `time`.\n  Default style is visible, opaque, `#ff3746` red and 4 px wide. When there\n  are no style keys, each curve draws in its own colour and width (visible\n  and opaque); while style keys exist, the sampled style overrides colour and\n  width for every curve. Opacity, colour and width interpolate linearly\n  between keys while visibility holds from each key until the next, and the\n  first and last key hold before and after the track. A key within 0.0001 s of `time` is replaced.\n  `surface.curve.remove_key` removes the nearest key within 0.05 s; `surface.curve.move_key` retimes that nearest key to a new time (replacing a key already at the target time);\n  `surface.curve.clear_keys` clears them all. Keys save in the optional\n  `surface_curve_animation` field, removing the last curve or baking clears\n  them, and Animate mode previews each curve's own colour and width when\n  there are no style keys, or the sampled style at the playhead when keys\n  exist. In the app, surface curve style keys draw as violet dots on the bottom row of the Animate timeline (hidden keys draw as hollow rings); click a dot to jump to its time and drag it to retime with snapping. `simp shot` draws visible surface curves over stills and animation\n  frames with each curve's own colour and width (or the sampled style when\n  keys exist) at the frame time, following the posed mesh and hiding samples behind mesh\n  geometry; when a tessellation preview is active (`tessellation_level > 0`),\n  shots skip curves because the preview has different face IDs, so bake the\n  curves or lower the level to export them.\n",
        simp_core::SURFACE_CURVE_SEGMENTS
    ));
    out.push_str("- `mesh.extrude` moves the selected faces along their area-weighted\n  region normal: positive `distance` pulls out and negative pushes in. Use a\n  non-zero distance: zero leaves zero-area side faces and fails `simp check`.\n  The moved top faces stay selected. `mesh.bevel` and `mesh.loop_cut` need\n  selected edges, not faces: after `mesh.extrude`, run `select.all` with\n  `mode: \"edge\"` before `mesh.bevel`.\n");
    out.push_str("- `mesh.push_pull` moves only the selected faces and adds a ring of\n  side faces around them. The new walls lie coplanar with the neighbouring\n  sides, so a box pushed on one axis is no longer six faces: pushing one face\n  by index after that moves only that face and leaves the coplanar walls\n  behind, which makes a cross-shaped solid. Select every coplanar face with\n  `select.faces` `by: \"normal\"` (it scans the whole mesh), or push each axis\n  while that box is the only geometry; use `by: \"index\"` for a one-face cap\n  such as a cylinder end. Pushing a face with a negative distance sinks it\n  into the solid and keeps the old rim.\n");
    out.push_str("- `mesh.transform` `scale` is one positive uniform float (no\n  non-uniform scale). `pivot: \"selection\"` (default) rotates and scales\n  about the average of the selected vertex positions, not the bounds centre;\n  `pivot: \"origin\"` uses the world origin. `translate` adds metres in world\n  space either way.\n\n");
    out.push_str("## Hair brush semantics\n\n");
    out.push_str("- Hair is a separate layer of guide polylines. Each guide has\n  `segments + 1` points from root to tip and draws one double-sided ribbon\n  with `2 * segments` triangles. Save files store guides and settings; ribbons\n  rebuild from guides.\n");
    out.push_str("- `hair.grow` scatters area-weighted, seeded roots over selected\n  faces (or all faces) along surface normals; repeat Grow extends the pattern.\n  The same mesh, selection, settings and seed give the same roots.\n");
    out.push_str("- `hair.stroke` brushes use dabs within `radius` metres of the hit\n  point. Weight is zero at the root and rises toward the tip with the falloff\n  curve; roots never move. `comb` moves points along the drag vector, `clump`\n  pulls points toward the picked guide's tip, and `trim` cuts guides at the hit\n  arc length and resamples them to `segments + 1` points (never shorter than one\n  segment). `smooth` smooths moved points; X/Y/Z symmetry mirrors dabs across\n  the matching object-space planes.\n");
    out.push_str("- `hair.set` updates length, width, segments, curl, seed, colour and\n  roughness without moving roots: new length scales from roots, new segments\n  resample by arc length, and seed affects only later Grow calls. Omitted\n  listed fields keep their previous values. `model` chooses strands, patches,\n  fur, leaves or feathers and changes the ribbon width and taper; `stiffness`\n  (0 soft and drooping, 1 straight) bends later Grow calls, not existing\n  guides. `hair.clear` removes guides and hair transform keys but keeps settings.\n\n");
    out.push_str("- `hair.set_key` stores one transform of the hair layer at `time`\n  in seconds: `translate` metres, `rotate` Euler XYZ degrees and `scale`\n  either one positive number or `[x, y, z]`. The transform acts about each\n  guide root: roots stay fixed under rotation and scale, and every guide\n  point rotates and scales from its root, then translates. Ribbon width and\n  curl also scale by the geometric mean of the scale axes, so shrinking a key\n  shrinks the whole ribbon with its guides. Omitted fields\n  keep the value sampled at `time`, or zero translation, identity rotation\n  and unit scale when there are no keys. `hair.remove_key` removes the\n  nearest key within 0.05 s; `hair.move_key` retimes that key to a new time\n  (replacing a key already within 0.0001 s of it); `hair.clear_keys` removes\n  every hair key. A key within 0.0001 s of `time` is replaced. Keys\n  interpolate linearly for translation and scale and slerp for rotation;\n  before the first key and after the last key the nearest key holds. Keys\n  save in the optional `hair_animation` field, and bad keys are refused on\n  load and save. In Animate mode the viewport previews the sampled hair at\n  the playhead; the shelf has Set Hair Key, Remove Hair Key and Clear Hair\n  Keys, and hair keys draw as green dots on the timeline that can be\n  hovered, clicked and dragged to retime with snapping. `simp shot --time`\n  and `simp shot --fps --duration` sample hair keys per frame. Scaling keys\n  from a tiny value to one grows leaves\n  or strands out from their roots.\n");
    out.push_str("## Sculpt semantics\n\n");
    out.push_str("- Sculpting keeps topology fixed: no brush adds or removes vertices,\n  edges or faces. `sculpt.stroke` applies one dab list with a falloff curve,\n  strength, radius and dab pressure. Brushes are `draw` (Ctrl pulls in with\n  `invert`), `grab` (moves by the dab drag vector), `smooth` (weighted Taubin),\n  `flatten`, `pinch` and `crease`. X/Y/Z symmetry mirrors dabs and snaps the\n  mirrored coordinates to 1e-5.\n");
    out.push_str("- Sculpting never remeshes. For finer detail, subdivide first with\n  `mesh.tessellate` (`bake: true`), then sculpt the denser mesh. A strongly\n  sculpted quad can become non-planar; that is expected with fixed topology,\n  and `simp check` reports faces above its planarity limit.\n");
    out.push_str("- A non-empty selection limits a brush to the selected vertices plus a\n  falloff ring into neighbours; the brush radius sets the ring width. Mask\n  values are 0..=1 per vertex and block or weaken the brush by `1 - mask`.\n  `sculpt.mask` paints or erases with dabs, and `clear: true` clears the mask.\n");
    out.push_str("- Sculpt brush defaults: radius 0.25 m (0.02..=2.0), strength 0.5\n  (0..=1), falloff `smooth`, pressure 1.0 per dab, symmetry off.\n\n");
    out.push_str("## Rig and weighting\n\n");
    out.push_str("- `rig.auto_bone` builds a skeleton from the mesh shape. It picks a body\n  axis (Y for upright models, otherwise the longest side), places hips, spine,\n  chest and head bones along the body, and adds bone chains from the nearest\n  body bone to any extremities that stick out of the body core. It also\n  binds distance weights in the same undo step.\n");
    out.push_str("- `rig.distance_weights` recomputes all skin weights from bone segments.\n  Each vertex takes the four nearest bones, weighted by\n  `1 / (distance + 0.0001)^power`, then normalized. `power` is 1..=8 and\n  defaults to 4.\n");
    out.push_str("- `rig.weight_paint` changes one bone's weight on vertices inside each\n  dab sphere (model-space `centre` and `radius`). The falloff is smooth from\n  the centre to the radius. `mode: \"paint\"` moves toward `weight`;\n  `mode: \"erase\"` moves toward 0 and never removes a vertex's last bone.\n  Other bones are rescaled so every vertex still sums to 1.\n");
    out.push_str("- `rig.add_bone` adds a rest bone (first bone becomes the root and\n  binds distance weights; later bones need `parent`). `rig.edit_bone` changes\n  a bone's name, rest head/tail or parent. `rig.remove_bone` removes one bone,\n  lifts its children to its parent (a root with several children is refused),\n  remaps weights and removes or shifts that bone's keyframes.\n");
    out.push_str("- `rig.set_key` stores a model-space head position and optional local\n  Euler XYZ rotation and scale for a bone at a time in seconds (replacing a key\n  within 0.0001 s); rotation and scale default to the current bone pose.\n  `scale` accepts one positive number for uniform scale or `[x, y, z]`; it\n  scales the bone around its posed head and children inherit it. `rig.remove_key`\n  removes the nearest key within 0.05 s; `rig.move_key` retimes that nearest\n  key to a new time (replacing a key already at the target time and\n  re-evaluating at optional `time`, default `to`); `rig.clear_path` clears one bone's\n  keys (re-evaluating remaining paths at its optional `time`, default 0 s) or\n  all paths; key edits and `rig.evaluate` rebuild the pose from rest before\n  applying paths. Between keys positions interpolate linearly, rotations\n  slerp and scales interpolate linearly; before the first and after the last\n  key the nearest key holds. The selected bone's\n  keyed path is saved in `animation` and drawn in the Animate viewport, with key\n  dots and a ring at the current time. In the app, the Animate shelf timeline\n  shows ticks, key dots and a draggable playhead, with Play/Pause looping from\n  0 to the timeline length; clicking a key dot selects its bone and exact key\n  time, dragging a key dot retimes it with snapping, prefers the selected\n  bone when keys overlap, and shows which bone's key is moving (Set Key\n  records the selected bone's posed head, local rotation and scale).\n  Animate rail tools Add Bone, Move Bone, Edit Bone and Remove Bone create\n  connected bones, pose bones and their skinned mesh, drag-edit joined chains\n  on the rest skeleton and click-remove bones in the viewport.\n");
    out.push_str("- `anim.add_preset` replaces every keyed path with a looping preset: `idle`, `walk`, `run`, `talk` or `wave`. Each preset writes ordinary position and rotation keys for the named main bones that exist (others are skipped, and the root or hips bone carries the bob); the last key repeats the first. Optional `time` (default 0 s) evaluates the new clip there. In Animate mode the shelf has Idle, Walk, Run, Talk and Wave buttons that apply the preset, set the timeline length to its loop and reset the playhead to 0 s.\n");
    out.push_str("- `rig.pose` sets a bone's local pose delta: `rotation` is local Euler\n  XYZ in degrees, `translation` is local metres and `scale` is one positive\n  number or `[x, y, z]`. Older pose and key files without `scale` load with\n  unit scale. Child bones inherit the\n  parent pose. `rig.reset_pose` clears every bone back to rest. Rest\n  positions and normals stay in the editable cage; use the rig and pose\n  together to deform model-space positions. In the app, Animate mode shows\n  the posed mesh, skeleton and posed weight overlay; the Move Bone rail tool\n  turns a bone with a drag (Shift-drag moves it), its children follow and the\n  weighted mesh moves in preview. Add Bone starts a new bone on its parent's\n  tail, and Edit Bone moves connected joints and children together. The shelf\n  sets the selected bone's timeline time and Set Key / Remove Key / Clear\n  Path, and the right panel pose angle fields edit the selected bone. A\n  whole-object mesh transform moves the rig. Edits that keep the vertex\n  count, such as moves and sculpting, keep the rig, pose and paths; the\n  pose is applied to the edited rest shape. Edits that change the vertex\n  count, such as push/pull, clear the rig, pose and paths. Adding geometry with\n  `mesh.generate` or `mesh.append_primitive` is the exception: adding a shape\n  extends the weights to the new vertices on the root bone and keeps the rig,\n  pose and paths.\n");
    out.push_str("- A saved `.simp` file keeps the rig skeleton, per-vertex skin weights\n  (`rig`), pose (`pose`) and keyed paths (`animation`). Every vertex needs at\n  least one weight and each vertex's weights must sum to 1 within 0.0001; bad\n  rig or animation data is refused on load and save. `simp check` reports rig\n  bones, weighted vertices, unweighted vertices, bad weight sums and rig\n  problems, and fails on any rig problem.\n\n");
    out.push_str("## Camera keys\n\n");
    out.push_str("- `camera.set_key` stores one orbit camera key at `time` in seconds:\n  `target` in metres, `distance` (zoom) 0.2..=200 m, `yaw` in radians around\n  +Y and `pitch` in radians above the horizon -1.55..=1.55. The default\n  camera is target [0, 0, 0], distance 3 m, yaw 0.7 rad and pitch 0.5 rad.\n  A key within 0.0001 s of `time` is replaced; omitted fields keep the camera\n  value sampled at `time`, or the default camera when no keys exist.\n- `camera.remove_key` removes the nearest key within 0.05 s. `camera.clear`\n  removes all camera keys. Camera keys save in the optional `camera` field.\n  Between keys every value interpolates linearly; before the first key and\n  after the last key the nearest key holds.\n- `simp shot --time T` (0..=600 s) evaluates keyed bone paths from rest at T,\n  samples the camera track at T and samples part visibility at T. When the\n  file has camera keys they set the shot camera instead of `--view`, so a\n  frame sequence cannot auto-zoom. Without camera keys, `--view` frames the\n  visible posed mesh. Without `--time`, `simp shot` keeps the saved pose,\n  saved hair and\n  `--view` framing as before and samples part visibility at 0 s. In the app,\n  timeline scrubbing and playback sample the camera track when present and\n  the hair keys in Animate mode; `camera.set_key` from the command bar\n  records the current time.\n- `simp shot --fps FPS --duration SECONDS --out <path>` renders an animation\n  natively. `FPS` is 1..=240 and `SECONDS` is greater than 0 and at most\n  600 s; both flags must be used together and cannot be combined with\n  `--time`. SIMP renders ceil(duration x fps) frames sampled from rest at\n  `i / fps` and streams them one at a time with no temporary `.simp` files\n  and no external ffmpeg. A new or empty folder path (no extension or an\n  existing folder) writes PNG frames `frame_000000.png`, `frame_000001.png`,\n  and so on. A `.apng` or `.png` path writes one lossless animated PNG that\n  plays once. A `.avi` path writes a Motion JPEG AVI with an index. `.mp4`,\n  `.webm`, `.mov`, `.mkv` and `.gif` are refused with a message to use\n  `.apng`, `.avi` or a frame folder. Camera keys set the camera at each\n  frame time; without camera keys the first frame's `--view` framing is held\n  for the whole clip so motion does not auto-zoom. The file needs at least\n  one keyed bone path, hair key, camera key or part visibility key. A new or empty target\n  is filled through a temporary file or folder that is renamed on success, so\n  a failed render leaves nothing at `--out`. The frame limit is 36000.\n");
    out.push_str("\n## Part visibility\n\n");
    out.push_str("- A connected mesh part is an edge-connected island of faces. Parts are\n  numbered from 0 by the lowest face index in each island, so separate\n  `mesh.append_primitive` or `mesh.generate` pieces have distinct stable part\n  indices until the face topology changes.\n");
    out.push_str("- `part.set_key` stores one discrete visibility key (`visible: true` or\n  `false`) at `time` in seconds. Give `part`, or omit it to key every part\n  touched by the selected faces, edges or vertices. A key within 0.0001 s of\n  `time` is replaced. Before the first key a part is visible; from each key\n  through the next key (and after the last key) its visibility holds.\n  `part.remove_key` removes the nearest key within 0.05 s; `part.clear` clears\n  one part's keys, or all part visibility keys when `part` is omitted.\n");
    out.push_str("- Visibility keys save in the optional `part_visibility` field. Hidden\n  parts are skipped by the viewport, painted UVs and `simp shot` stills and\n  animation frames; shot framing uses the visible bounds. `simp shot` samples\n  visibility at `--time` when given, otherwise at 0 s, and `simp shot --fps\n  --duration` samples every frame. A file whose only animation is part\n  visibility is valid for `--time` and `--fps --duration`. Visibility hides\n  mesh faces only; hair guides stay visible (animate them with hair keys). In the app, hidden parts are\n  skipped by picking, box selection, selection and weight overlays and the\n  sculpt mask, and visibility-only clips can be played from the Animate\n  shelf. Changing face topology clears the visibility keys; transforms,\n  sculpting and deformation keep them. Live tessellation previews inherit\n  their cage faces' visibility; bevel previews draw all faces until applied,\n  and applying a bevel clears the visibility keys.\n");
    out.push_str("\n## Timeline markers\n\n");
    out.push_str("- `marker.set` stores one named timeline marker at `time` in seconds\n  (0..=600), for example `Start` and `Stop` around an animation section.\n  Names are trimmed and must be 1..=64 characters. Setting an existing name\n  moves that marker; other names at the same time are kept. Markers sort by\n  time, then by name, and times above 600 s are refused.\n");
    out.push_str("- `marker.remove` removes the marker named by `name`; give `time` too\n  to require that marker to sit within 0.05 s of that time. Without `name`,\n  it removes the nearest marker within 0.05 s of `time`. `marker.clear`\n  removes every marker. Each change is one undo step.\n");
    out.push_str("- Markers save in the optional `markers` field as\n  `{\"markers\":[{\"name\":\"Start\",\"time\":0.0}]}`; file records must already\n  be trimmed and sorted by time then name, and bad, untrimmed, unsorted,\n  duplicate or out-of-range markers are refused on load and save. In Animate\n  mode markers draw as cyan flags at the top of the timeline; hovering shows\n  the name and time, clicking a flag jumps the playhead there and fills the\n  shelf marker name field, and the marker at the playhead shows its label\n  when nothing is hovered. Drag a flag to retime it; marker times snap to the\n  nearest 24 fps animation frame (1/24 s) inside the clip, and Escape cancels\n  a drag. While a marker drag is active, a red Cancel button appears at the\n  bottom right of the timeline, below the marker flag band; releasing the\n  pointer on Cancel or tapping it with another finger restores the old marker\n  and playhead. A browser pointercancel or touchcancel interruption also\n  cancels the drag and releases the pointer.\n  The shelf has a marker name field and Set Marker (snaps the playhead\n  and new marker to the nearest 24 fps frame), Remove Marker, Prev Marker\n  and Next Marker (jump the playhead to the previous or next distinct marker\n  time without moving markers and stop playback; markers sharing a time\n  count as one stop and the first sorted name there is selected; each button\n  is disabled when no marker lies that way), Marker -1f and Marker +1f (step\n  the selected marker by one frame), and Clear Markers buttons. Markers at\n  the same time (within 0.1 ms) share one flag; repeated\n  clicks or taps on that flag cycle through them in name order. A click\n  selects the next marker after the marker selected at the playhead, or the\n  first sorted name when no marker at that time is selected. When several\n  share a time, the status reports the marker's position, for example\n  `(2 of 3 at this time)`. The marker named in the shelf field at the\n  playhead wins, else the nearest marker within 0.05 s is selected for the\n  label, hover, dragging, Remove Marker and the frame steps. In the compact\n  touch layout the marker controls are 36 px tall and flags have a wider\n  grab band. Markers extend the timeline end for the document, but a\n  marker-only file is not an animation clip for `simp shot --time` or\n  `--fps`.\n");
    out.push('\n');
    out.push_str("## Paint semantics\n\n");
    out.push_str("- Paint has two exclusive modes: Pixel and Vector. `paint.mode` chooses\n  `pixel` or `vector`; changing the mode fails while any pixel texel or\n  vector shape exists and works again after `paint.clear` empties every\n  layer. Empty unwrapped paint keeps its UVs when the mode changes.\n- `paint.unwrap` runs auto UV unwrap with xatlas and creates six\n  channels (`base`, `roughness`, `metalness`, `height`, `occlusion`,\n  `emissive`), each with three layers named Base, Detail and Accent.\n  Resolution defaults to 1024 and ranges 64..=2048. Optional `mode` is\n  `pixel` or `vector`; when omitted the saved mode is used, or Pixel when\n  unset. Unwrap replaces existing paint as one undo step; changing to a\n  different mode fails while the current mode holds paint content.\n");
    out.push_str("- The base and emissive channels are sRGB colour painted through\n  `color`; roughness, metalness, height and occlusion are scalar values in\n  0..=1 painted through `value`. Height `invert: true` flips the value, so\n  painting with value 1 lowers the surface; other channels ignore `invert`.\n  `paint.fill` also accepts `invert` for height. Layer blend modes are\n  `normal`, `multiply`, `add`, `overlay` and `erase`; `paint.set` changes a\n  layer name, blend mode and opacity (0..=1).\n");
    out.push_str("- `paint.stroke` takes UV-space dabs (`uv` in 0..=1, optional\n  `pressure` 0..=1) and a radius in UV units (0.001..=0.5, default 0.05),\n  with hardness, flow and opacity. `paint.fill` fills the whole layer or\n  one UV island at the given `uv`. `paint.clear` clears one layer when\n  `channel` is given, or every layer when omitted. `paint.mirror` copies a\n  layer across the U or V centre line. Painting only changes texels covered\n  by UV triangles; compositing bleeds uncovered texels 4 px outward for\n  seam padding. xatlas splits every part into several small UV islands\n  (charts), so one part usually spans many charts. `paint.fill` with `uv`\n  flood-fills the connected covered texels under that point (one whole\n  chart) and fails when the point is not a covered texel, so give a point\n  well inside a face rather than on an edge or corner. `paint.stroke` dabs\n  are not clipped to one island: every covered texel inside `radius` takes\n  paint, including other charts within reach, so keep the radius small near\n  chart borders. Saved painted documents keep the mapping in `doc.json` as\n  `paint.uv.faces` (UVs per face corner, same order as `faces`) and\n  `paint.uv.corner_verts`, for scripts that colour or sample by UV.\n");
    out.push_str("- Default background values are the material base colour (#ced7e5),\n  roughness 0.65, metalness 0, height 0.5, occlusion 1 (white) and emissive\n  black (#000000). Height bakes to a tangent-space normal map in glTF/OpenGL\n  convention (+X right, +Y up; flat normals are 128, 128, 255). `paint.unwrap`\n  or another mesh topology change clears\n  stale paint. `mesh.generate` and `mesh.append_primitive` keep existing paint\n  and pack new faces into free atlas cells of their own, so old painted faces\n  and layers stay untouched; when the atlas has no free space for every new\n  face the command fails and asks for a higher paint resolution. Free margins\n  and cell size shrink on small 64 px atlases, where new cells can sit next\n  to old charts with little or no padding.\n");
    out.push_str("- In the app, Paint mode shows a UV Editor beside the model. Brush, Erase,\n  Fill and Pick work on the model faces and directly in the UV Editor. The UV\n  Editor shows the active channel texture and a live preview while either one\n  is painted. In the browser demo, Auto unwrap uses box projection; the hover\n  hint and Paint panel note say full unwrap is only in the Release version.\n");
    out.push_str("- Vector mode stores flat paint as closed filled shapes and linear or\n  radial gradients in 18 layers: `base`, `roughness`, `metalness`, `height`,\n  `occlusion` and `emissive`, three layers each. `paint.shape.add` appends\n  one or more shape inputs (`circle`, `ellipse`, `rect` or `polygon`) as one\n  undo step and reports `added` ids; `paint.shape.update` replaces one shape\n  by id, `paint.shape.remove` deletes it, and `paint.shape.pick` returns the\n  topmost shape under a UV point without an undo step. Colour channels use\n  `color` (`#rrggbb`) and scalar channels use `value` (0..=1); gradients have\n  2..=8 stops. There are no strokes, widths, text, filters, holes, clip paths\n  or mesh warp. In Vector mode `paint.stroke`, `paint.fill` and `paint.mirror`\n  fail with a Pixel-only message; shape commands need unwrapped Vector paint.\n  `paint.set` edits layer names, blends and opacity in either mode.\n");
    out.push_str("- Painted documents save as a `simp` ZIP container with `doc.json`,\n  `meta.json` and layer PNGs under `tex/`; unpainted documents stay JSON.\n  Vector documents save `doc.json`, `meta.json`, source `vector.json` and\n  `preview.png`, with no `tex/` entries and no texture fields. Plain mode-only\n  files carry top-level `paint_mode`. Older 4-channel painted files still load\n  with empty occlusion and emissive channels. `io.export` embeds base colour,\n  metallic-roughness (ORM with occlusion in R when occlusion is painted),\n  baked normal and optional emissive PNGs in GLB with `TANGENT` and writes OBJ\n  `vt` plus texture maps (including `map_Ke` when emissive is painted) when\n  paint is active and matches the exported mesh. Vector exports accept\n  `bake_resolution` from 64 to 8192, defaulting to the preview resolution;\n  larger bakes are offline CPU work and never change the stored preview size.\n  `io.export_vector_uvs` writes `uv.svg`, one SVG per non-empty layer under\n  `layers/<channel>/<layer>.svg`, export manifest `vector.json` and\n  `preview.png`; it needs an unwrapped Vector document and follows the same\n  loss warning and `confirm_loss` flow. `io.export` bakes Vector paint into fixed\n  PNG maps (Baked UVs); `io.export_vector_uvs` keeps editable polygon shapes\n  as SVG (Keep Poly Shapes); `io.export_impostor` ignores paint and keeps\n  only the flat mesh colour and hair.\n\n");
    out.push_str("## Procedural generators\n\n");
    let kinds = simp_core::generate::KINDS
        .iter()
        .map(|kind| format!("`{kind}`"))
        .collect::<Vec<_>>()
        .join(", ");
    out.push_str(&format!(
        "- `mesh.generate` adds a deterministic procedural base beside the\n  current model (or replaces an empty document). Kinds are {kinds}.\n"
    ));
    out.push_str("- The same `kind`, `seed`, `size` and `poly` always give the same\n  mesh. `poly` is `low` (default, game-ready; same output as earlier SIMP\n  versions) or `high` (twice the tube and cone sides, one more ellipsoid\n  subdivision, twice the shell ribs). `mesh.add_primitive` and\n  `mesh.append_primitive` also take `poly`: high gives the plane a 4x4 grid,\n  cylinder and cone 32 sides, icosphere subdivision 2 and quadsphere\n  subdivision 3; the cube is unchanged. High-poly shapes also pass\n  `simp check` and stay under the low-poly triangle budget guidelines in\n  `docs/ai/CHECKS.md`.\n");
    out.push_str("- `mesh.generate` accepts optional `paint_mode` (`pixel` or `vector`).\n  A bad name fails before generating. A mode change with paint content fails\n  with the `paint.mode` lock message; empty unwrapped paint keeps its UV\n  layout, and an unset document adopts the requested mode in the same undo\n  step. When omitted, the current mode stays. A call without `paint` still\n  generates without adding paint.\n- Generator paint uses optional `paint`: `false` or omitted adds no paint,\n  `true` uses the recommended colours and pattern, and an object takes\n  `mode` (`pixel` or `vector`), `colors` (an object keyed by the kind's\n  colour keys, using `#rrggbb`) and `pattern` (`solid`, `stripes`, `spots`,\n  `checker`, `scales`, `waves` or `chevrons`; `bands`, `checks`, `shingles`,\n  `wave` and `chevron` are accepted aliases).\n  Each kind has three labelled colours with recommended defaults; for example\n  mushroom uses `cap`, `stem` and `spots`, and bushy_tree uses `leaves`,\n  `trunk` and `fruit`. Omitted colours and pattern use those defaults. Unknown\n  colour keys, bad colours, unsupported patterns, a missing mode or a locked\n  mode change fail before generating. Paint is applied to the Base layer of\n  the new faces. Solid paints each face region flat. Every patterned recipe\n  uses one 3D frame so its shapes continue across face edges: stripes use\n  diagonal bands, spots use jittered round discs, checker uses a 3x3x3 grid\n  of alternating primary and secondary cells, and scales use a dense lattice of\n  overlapping round scale discs in primary, secondary and accent colours (fish, snake,\n  shell and building kinds offer scales; the `shingles` alias selects the\n  same pattern). Waves and chevrons fold horizontal bands over a diagonal\n  driver coordinate: waves ripple twice across it with a triangle wave, and\n  chevrons bend at a straight seam. Pixel rasterizes the pattern per texel\n  with antialiasing, and Vector adds editable polygons clipped to face charts\n  (stripe, wave and chevron bands, checker cells and smooth round-spot and\n  scale outlines over the opaque face colours). Old faces and their paint\n  stay unchanged, and generating a painted shape on an empty document is one\n  undo step.\n");
    out.push_str("- Results sit on the ground (lowest point at y = 0), use closed outward\n  parts, and pass `simp check`. `size` is clamped to 0.05..=100 m.\n  `spiral_shell` is a flat coiled shell lying about Y (spiral in XZ,\n  thickness on Y; 142 faces in low poly, about 0.5–0.6 m across and 0.29 m\n  thick at size 1, seed changes the coil); rotate it upright to read as a\n  spiral shell from the side.\n  `bushy_tree` is the former `tree` (the `tree` id still works as an alias).\n  Seeds change shape, proportions, details and, where applicable, part counts\n  of every kind, not only small jitter. `leafy_tree` builds a bare trunk, four to six main\n  branches with forks and a top leader; branch count, trunk height, branch\n  angles, spread, forks and leaf length, curl, roughness, stiffness and tint\n  all follow the seed. Its foliage is grown on the branch-end faces with the\n  Hair Leaves model (96 guides, 4 segments), so its leaves are a normal hair\n  layer that can be keyed and groomed. On an empty document it installs\n  that hair and its settings; on a non-empty document an empty hair layer\n  adopts them, while a populated layer keeps its settings and gains the\n  new guides up to the 1024 guide cap only when it already uses the Leaves\n  model. A populated layer of another model is refused so the foliage does\n  not change model; clear the hair first. The generated hair moves with the\n  shape when it is placed beside an existing model.\n");
    out.push_str("- Furry quadrupeds (`quadruped`, `dog`, `cat`, `bear`, `fox`, `koala`,\n  `capybara`), `biped`, `biped_sasquatch` and `carpet` (a low shag rug with\n  fringe) grow a Fur hair layer with the Hair > Fur model. Furry creatures\n  grow   fur on body faces that do not look down at the ground and keep eyes and\n  noses bare; `carpet` grows fur on upward-facing faces. `biped_man`,\n  `biped_woman` and `biped_alien` stay bare, and `carpet` is the only\n  furnishing and everyday object that grows fur. On an empty document the fur is installed with\n  its settings; on a non-empty document an empty hair layer adopts it, a\n  populated Fur layer keeps its settings and gains the new guides up to the\n  1024 guide cap, and a populated layer of another model is refused so the\n  generated fur does not change model; clear the hair first. The generated\n  fur moves with the shape when it is placed beside an existing model.\n");
    out.push_str("- On a non-empty model, the new shape is placed beside the existing\n  +X bounds by the same rule as `mesh.append_primitive` without `translate`\n  (gap 0.05 m, or 10% of `size` when larger; X only, so its lowest point\n  stays at y = 0 and z is unchanged) and its new faces become the selection.\n  `mesh.generate` has no `translate` param: translate the selection to cancel\n  that offset before scaling or positioning the shape. Existing geometry,\n  hair, mask, paint, rig, pose and keyframe paths stay. New vertices start\n  unmasked; with a rig they follow the root bone. New faces get their own\n  non-overlapping atlas cells in free UV space, with margins around old charts\n  when they fit, so existing painted faces and layers stay. When the free\n  space cannot fit every new face, the command fails and suggests a higher\n  paint resolution or a fresh unwrap. The live tessellation preview resets.\n  One undo step restores the previous model.\n");
    out.push_str("- In the app, press N to open the right panel and use the Generator\n  section: choose a category (Plants, Trees, Fungi, Sea life, Creatures,\n  Platforms, Rocks & minerals, Tools, Buildings, Office, Building interior or\n  Everyday items), choose a type in the second dropdown (Biped and Quadruped\n  open a subtype dropdown for animals and humanoids such as Dog, Cat, Bear,\n  Fox, Koala, Capybara, Snake, Man, Woman, Sasquatch or Alien), choose the poly\n  count (Low or High), set the seed and size, turn on Paint colors if you\n  want paint, choose Pixel or Vector, pick the labelled colours and, when\n  offered, the pattern, then click Generate. The colour pickers start with\n  the recommended defaults for the chosen kind and reset them when the kind\n  changes. On an empty document, the first-run Generate… button opens the\n  panel with only the Generator section. Generate runs `mesh.generate` through the command registry, so\n  the panel and command bar build the same shape. The Random button picks a new seed and leaves it visible. Turn on\n  Auto random seed to pick a new visible seed before each Generate; turn it\n  off to repeat the seed shown. The browser demo lists every kind, marks kinds\n  missing from the demo as `(Release version only)`, and Generate on them\n  keeps the current model and reports that the kind is only in the Release\n  version.\n\n");
    out.push_str("## Limits\n\n");
    out.push_str("- Hair: 1024 guides maximum (grow count 1..=1024, default 256),\n  segments 2..=8 (default 5), length 0.01..=2.0 m (default 0.2), width\n  0.002..=0.05 m (default 0.008), curl, roughness and stiffness 0..=1,\n  seed u32, colour `#rrggbb` (default `#3b2a1e`), model strands/patches/\n  fur/leaves/feathers. At the cap of 1024 guides and 8 segments there are 16,384\n  hair triangles.\n");
    out.push_str("- Brush defaults: radius 0.08 m (0.005..=1.0), strength 0.5\n  (0..=1), falloff `smooth` (also `sphere`, `sharp`, `linear`, `constant`),\n  smoothing off, symmetry off. `dabs` must be non-empty.\n");
    out.push_str("- Undo history keeps 100 steps. Hair does not change mesh topology\n  and is not counted in mesh manifold checks.\n\n");
    out.push_str("## How to verify work\n\n");
    out.push_str("- Start from `skills/simp/SKILL.md`, `docs/ai/CHECKS.md` and the\n  tested recipes in `docs/ai/RECIPES/` (01 chair block-out, 02 smooth\n  bevel, 03 wood paint, 04 Bevy export, 05 seam and non-manifold repair,\n  06 paint detail, 07 imposter card, 08 drawn window, 09 rig and walk,\n  10 hair). Each recipe markdown holds the same JSON as its `.json` file\n  and runs clean in CI.\n");
    out.push_str("- Call commands from a script and check the exit status and\n  `--json` result: `simp run script.json --doc model.simp --json`.\n");
    out.push_str("- Probe one command on a fresh document with\n  `simp cmd <id> --param value ...`, or load a saved document with\n  `simp cmd --doc model.simp <id> ...` (the file is not changed).\n");
    out.push_str("- Run `simp check model.simp [--json]` to check topology, face\n  planarity, flipped or inside-out normals, zero-volume closed shells,\n  loose vertices, hair counts, rig bones and skin weights (unweighted\n  vertices and weight sums not 1), finite positions/normals and zero-area\n  triangles. An empty document fails. Open meshes and n-gons are reported\n  as counts; it exits 1 on a problem. `--json` includes `bounds_min`,\n  `bounds_max` and `dimensions` as `[x, y, z]` metres for the checked mesh\n  (`dimensions` is `bounds_max - bounds_min`; hair is not counted; all three\n  are `null` when the mesh has no vertices).\n  `simp check model.simp --card` also bakes the default 8 x 4 imposter card,\n  draws mesh and card from 16 directions at a fixed size and adds a `card`\n  object to `--json`: mean\n  pixel difference under 4/255, fewer than 1.5% of pixels differ by more\n  than 32, every cell has coverage, alpha and normal agree, JSON sizes\n  match the PNGs, the exported folder and both shaders verify, and the\n  parallax shift stays inside its clamp.\n");
    out.push_str("- Render a headless preview with `simp shot model.simp --view iso --out\n  shot.png`. Views are `iso` (default), `front`, `back`, `left`, `right`,\n  `top` and `bottom`. The PNG is 1280×800 and uses the same grid, lighting,\n  material colour, tessellation preview, paint and hair as the app viewport.\n  A saved non-rest pose is applied when its vertex count matches the preview\n  mesh, and hidden parts are skipped. Add `--time T` (0..=600 s) to evaluate\n  keyed bone paths from rest at T and sample hair, part visibility, surface\n  curve style and the camera at T. If the\n  file has camera keys, they set the camera at T instead of `--view`, so the\n  framing does not auto-zoom; without camera keys, `--view` frames the\n  visible posed mesh. `--time` needs at least one keyed bone path, hair key, camera key,\n  part visibility key or surface curve style key. Without `--time`, the saved\n  pose and `--view` framing stay unchanged and visible parts and surface curve\n  style are sampled at 0 s.\n  `--out` must not be the input `.simp` file. For a native animation, add\n  `--fps FPS --duration SECONDS` (1..=240 fps, greater than 0 and at most\n  600 s, no `--time`). `--out` may be a new or empty folder for a PNG frame\n  sequence (`frame_000000.png` and so on), a `.apng`/`.png` file for an\n  animated PNG, or an `.avi` file for an MJPEG AVI. Frames sample bones from\n  rest, hair keys and part visibility at each frame time; camera keys set\n  the camera at each time, and without camera keys the first frame's `--view`\n  framing is held so the clip does not auto-zoom. No temporary `.simp` files\n  or external ffmpeg are used; frames are streamed and staged atomically.\n  The file needs a keyed bone path, hair key, camera key, part visibility key or\n  surface curve style key. Hair keys also make a file valid for `--time` and\n  `--fps --duration`. Visible surface curves draw over stills and frames with\n  each curve's own colour and width (default red 4 px), or the sampled style\n  when style keys exist, following the posed mesh and hiding\n  samples behind mesh geometry.\n  `simp shot` opens no window, prints `wrote <path>\n  (1280x800)` for a still or `wrote <path> (<n> PNG/APNG/MJPEG AVI frames,\n  1280x800, ... fps, ... s)` for an animation, writes nothing on failure and\n  exits 1 for a missing or empty file, bad view, bad time, bad fps or\n  duration, unsupported output, same-path output or render error.\n");
    out.push_str("- Export with `io.export`: GLB bakes polygon faces to ear-clipped\n  triangles with soft normals from the mesh shade angle and edge overrides,\n  and adds hair ribbons as a second mesh with a double-sided PBR material;\n  an active paint layer adds `TEXCOORD_0`, `TANGENT` and embedded base\n  colour, metallic-roughness and normal PNGs. A painted occlusion channel\n  packs occlusion into the R channel of the metallic-roughness ORM image and\n  adds `occlusionTexture`; a painted emissive channel adds an embedded sRGB\n  map, `emissiveTexture` and `emissiveFactor: [1, 1, 1]`. OBJ adds hair\n  triangles with an MTL `Hair` material, and paint adds `vt` lines and\n  `map_Kd` / `norm` / `map_Pr` / `map_Pm` textures named after the OBJ file,\n  plus `map_Ke` and an emissive PNG when emissive is painted. Occlusion is\n  GLB-only because OBJ MTL has no standard occlusion map.\n  `io.export_impostor` bakes hair into the card atlas. A live Catmull-Clark\n  preview is baked into exports, card bakes and `simp check` without\n  changing the cage; paint export needs the cage, so set the preview level\n  to 0 before export (baking the preview clears paint). `io.export_impostor`\n  accepts `views` (`8x4`), `cell` (256), `coverage` (`hemi` or `full`) and\n  `shader` (`bevy` or alias `wesl`, or `wgsl`); the folder always gets\n  `albedo.png`, `normal_depth.png`, `impostor.json`, `impostor.wesl`,\n  `impostor.wgsl`, `bevy_impostor/` and `README.md`. The app's Export\n  dialog shows presets Quick card and Full card, the shader choice, a\n  turntable card and mesh preview drawn with the shipped shader, the worst\n  angle and the card limits. For an unwrapped Vector document it also has a\n  Vector paint choice: Baked UVs (default) enables GLB, OBJ and card with\n  baked PNG maps and disables Export Vector UVs with a hint; Keep Poly Shapes\n  disables those baked export buttons with hints and enables Export Vector\n  UVs for editable SVG polygon shapes. Keep Poly Shapes is disabled with a hint outside unwrapped Vector\n  paint; the choice is remembered when the dialog is reopened.\n");
    out.push_str("- Exports run a shared loss preflight first. Vector documents add\n  warnings for lost editable vector layers, lost vector shape editing and\n  lost resolution independence on GLB, OBJ and card exports; Vector UVs keeps\n  the editable vector paint. Card exports leave out the mesh geometry (one quad\n  with a baked atlas),\n  active paint detail and PBR maps (the card keeps the flat mesh colour and\n  hair), hair guides, rig, current pose and animation clips. Vector UVs\n  exports leave out mesh geometry, baked PBR maps including the normal map,\n  hair, rig and animation. OBJ leaves out a painted occlusion channel. GLB,\n  OBJ and card exports leave out the rig, current pose and animation clips\n  when present. Without `confirm_loss: true`, an export with lost items\n  fails, writes nothing, and lists every item; the failure report carries\n  the same JSON list. With `confirm_loss: true`, it writes once and returns\n  a receipt with `target`, `path`, `files`, `bake_resolution` (GLB/OBJ with\n  active paint), `confirmed_loss` and `lost`. Vector UVs receipts list\n  `uv.svg`, layer SVGs, `vector.json` and `preview.png` and omit\n  `bake_resolution`. The GUI shows the same list after the destination is\n  picked, with Cancel (default, Escape and backdrop cancel) and Export\n  anyway. In Keep Poly Shapes mode Export GLB, Export OBJ and Export card are\n  disabled with hints; Baked UVs restores them and disables Export Vector UVs\n  until Keep Poly Shapes is selected. Use `simp cmd --json <id> ...` for `{\"ok\", \"command\",\n  \"report\"}` output, and `simp run file.json --json` to include `reports`\n  for commands that set one.\n");
    out.push_str("- Load the saved `.simp` file again and inspect counts, hair guides\n  and settings, paint layers and `validate::check` topology in tests.\n");
    out.push_str("- Regenerate this manual and `TOOLS.json` with\n  `simp docs --out docs/ai`; the docs inventory tests fail if they drift.\n");
    out.push_str("- In the GUI, check the viewport and status line; Hair mode is tab 5\n  and shows hair and total triangle counts.\n\n");
    out.push_str("## Commands\n\n");
    for cmd in COMMANDS {
        let entry =
            command_entry(cmd.id).unwrap_or_else(|| panic!("missing docs metadata for {}", cmd.id));
        out.push_str(&format!("### `{}`\n\n", cmd.id));
        out.push_str(&format!("{}\n\n", cmd.summary));
        out.push_str(&format!(
            "- Undo: `{}`\n",
            entry["undo"].as_str().unwrap_or("none")
        ));
        let preconditions = entry["preconditions"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("; ")
            })
            .unwrap_or_default();
        if preconditions.is_empty() {
            out.push_str("- Preconditions: none\n");
        } else {
            out.push_str(&format!("- Preconditions: {preconditions}\n"));
        }
        out.push_str("- CLI:\n\n```sh\n");
        out.push_str(&cli_line(cmd.id, &entry["example"]));
        out.push_str("\n```\n\n");
        out.push_str(&format!("- Script call: `{}`\n", entry["example"]));
        if let Some(params) = entry["params"].as_object().filter(|p| !p.is_empty()) {
            out.push_str("- Parameters:\n");
            for (name, spec) in params {
                out.push_str(&param_line(name, spec));
                out.push('\n');
            }
        } else {
            out.push_str("- Parameters: none\n");
        }
        out.push('\n');
    }
    out
}

/// Write `TOOLS.json` and `MANUAL.md` into `out_dir`.
pub fn write_docs(out_dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out_dir)
        .map_err(|error| format!("cannot create {}: {error}", out_dir.display()))?;
    let tools_path = out_dir.join("TOOLS.json");
    std::fs::write(&tools_path, tools_json())
        .map_err(|error| format!("cannot write {}: {error}", tools_path.display()))?;
    let manual_path = out_dir.join("MANUAL.md");
    std::fs::write(&manual_path, manual_md())
        .map_err(|error| format!("cannot write {}: {error}", manual_path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Document, check_document, run_json};
    use serde_json::Value;

    fn hair_entry<'a>(tools: &'a Value, id: &str) -> &'a Value {
        tools["commands"]
            .as_array()
            .expect("commands array")
            .iter()
            .find(|entry| entry["id"] == id)
            .unwrap_or_else(|| panic!("missing {id}"))
    }

    fn recipe_markdown() -> &'static str {
        include_str!("../../../docs/ai/RECIPES/10-grow-and-comb-hair.md")
    }

    fn recipe_json() -> &'static str {
        include_str!("../../../docs/ai/RECIPES/10-grow-and-comb-hair.json")
    }

    fn recipe_block(markdown: &str) -> &str {
        let start =
            markdown.find("```json\n").expect("recipe has a JSON block") + "```json\n".len();
        let rest = &markdown[start..];
        let end = rest.find("\n```").expect("recipe JSON block ends");
        rest[..end].trim()
    }

    #[test]
    fn registry_and_tools_json_have_the_same_commands() {
        let tools = tools_json_value();
        assert_eq!(tools["version"], json!(TOOLS_VERSION));
        assert_eq!(tools["interfaces"]["mcp"]["status"], "deprecated");
        assert_eq!(tools["interfaces"]["mcp"]["supported"], true);
        assert_eq!(tools["interfaces"]["plugin"]["status"], "supported");
        assert_eq!(tools["interfaces"]["plugin"]["preferred"], true);
        let entries = tools["commands"].as_array().expect("commands array");
        let ids: Vec<&str> = entries
            .iter()
            .map(|entry| entry["id"].as_str().expect("id"))
            .collect();
        let expected: Vec<&str> = COMMANDS.iter().map(|cmd| cmd.id).collect();
        assert_eq!(ids, expected, "TOOLS.json must follow COMMANDS");
        assert_eq!(
            command_entry("nope.missing"),
            None,
            "unknown ids have no schema"
        );
    }

    fn check_schema_value(spec: &Value, value: &Value, path: &str) {
        let kind = spec["type"].as_str().expect("schema type");
        match kind {
            "int" => {
                assert!(
                    value.is_i64() || value.is_u64(),
                    "{path}: expected int, got {value}"
                );
                if let Some(range) = spec["range"].as_array() {
                    let number = value.as_f64().expect("number");
                    assert!(
                        number >= range[0].as_f64().expect("low")
                            && number <= range[1].as_f64().expect("high"),
                        "{path}: {value} is outside range {}",
                        spec["range"]
                    );
                }
            }
            "float" => {
                let number = value
                    .as_f64()
                    .unwrap_or_else(|| panic!("{path}: expected float, got {value}"));
                if let Some(range) = spec["range"].as_array() {
                    assert!(
                        number >= range[0].as_f64().expect("low")
                            && number <= range[1].as_f64().expect("high"),
                        "{path}: {value} is outside range {}",
                        spec["range"]
                    );
                }
            }
            "bool" => assert!(value.is_boolean(), "{path}: expected bool, got {value}"),
            "string" => {
                let text = value
                    .as_str()
                    .unwrap_or_else(|| panic!("{path}: expected string, got {value}"));
                if let Some(values) = spec["enum"].as_array() {
                    assert!(
                        values.iter().any(|item| item == value),
                        "{path}: `{text}` is not in {}",
                        spec["enum"]
                    );
                }
                if let Some(pattern) = spec["pattern"].as_str() {
                    assert_eq!(pattern, "^#[0-9a-fA-F]{6}$");
                    assert!(
                        text.len() == 7
                            && text.starts_with('#')
                            && text[1..].bytes().all(|byte| byte.is_ascii_hexdigit()),
                        "{path}: `{text}` does not match {pattern}"
                    );
                }
            }
            "vec3" => {
                let items = value
                    .as_array()
                    .unwrap_or_else(|| panic!("{path}: expected vec3, got {value}"));
                assert_eq!(items.len(), 3, "{path}: vec3 needs 3 numbers");
                assert!(items.iter().all(Value::is_number), "{path}: vec3 numbers");
            }
            "vec2" => {
                let items = value
                    .as_array()
                    .unwrap_or_else(|| panic!("{path}: expected vec2, got {value}"));
                assert_eq!(items.len(), 2, "{path}: vec2 needs 2 numbers");
                assert!(items.iter().all(Value::is_number), "{path}: vec2 numbers");
            }
            "vec3[]" => {
                let items = value
                    .as_array()
                    .unwrap_or_else(|| panic!("{path}: expected vec3[], got {value}"));
                let min_items = spec["min_items"].as_u64().unwrap_or(0) as usize;
                assert!(items.len() >= min_items, "{path}: needs {min_items} items");
                for (index, item) in items.iter().enumerate() {
                    let mut item_spec = spec.clone();
                    item_spec["type"] = json!("vec3");
                    check_schema_value(&item_spec, item, &format!("{path}[{index}]"));
                }
            }
            "vec2[]" => {
                let items = value
                    .as_array()
                    .unwrap_or_else(|| panic!("{path}: expected vec2[], got {value}"));
                let min_items = spec["min_items"].as_u64().unwrap_or(0) as usize;
                assert!(items.len() >= min_items, "{path}: needs {min_items} items");
                for (index, item) in items.iter().enumerate() {
                    let mut item_spec = spec.clone();
                    item_spec["type"] = json!("vec2");
                    check_schema_value(&item_spec, item, &format!("{path}[{index}]"));
                }
            }
            "int[]" => {
                let items = value
                    .as_array()
                    .unwrap_or_else(|| panic!("{path}: expected int[], got {value}"));
                let min_items = spec["min_items"].as_u64().unwrap_or(0) as usize;
                assert!(items.len() >= min_items, "{path}: needs {min_items} items");
                assert!(
                    items.iter().all(|item| item.is_i64() || item.is_u64()),
                    "{path}: expected int[] items, got {value}"
                );
            }
            "object" => {
                let object = value
                    .as_object()
                    .unwrap_or_else(|| panic!("{path}: expected object, got {value}"));
                if let Some(properties) = spec["properties"].as_object() {
                    for (name, child) in object {
                        let child_spec = properties
                            .get(name)
                            .unwrap_or_else(|| panic!("{path}.{name}: unknown property"));
                        check_schema_value(child_spec, child, &format!("{path}.{name}"));
                    }
                    for name in properties.keys() {
                        assert!(
                            object.contains_key(name),
                            "{path}: missing property `{name}`"
                        );
                    }
                }
            }
            "object[]" => {
                let items = value
                    .as_array()
                    .unwrap_or_else(|| panic!("{path}: expected object[], got {value}"));
                let min_items = spec["min_items"].as_u64().unwrap_or(0) as usize;
                assert!(items.len() >= min_items, "{path}: needs {min_items} items");
                let item_spec = spec.get("items").expect("object[] items schema");
                for (index, item) in items.iter().enumerate() {
                    check_schema_value(item_spec, item, &format!("{path}[{index}]"));
                }
            }
            other => panic!("{path}: unknown schema type {other}"),
        }
    }

    #[test]
    fn every_schema_entry_has_the_same_keys_and_a_valid_example() {
        let manual = manual_md();
        let mut entries = 0;
        for cmd in COMMANDS {
            entries += 1;
            let entry = command_entry(cmd.id).unwrap_or_else(|| panic!("no schema for {}", cmd.id));
            let object = entry.as_object().expect("schema entry is an object");
            let keys: Vec<&str> = object.keys().map(String::as_str).collect();
            assert_eq!(
                keys,
                vec!["example", "id", "params", "preconditions", "title", "undo"],
                "{} schema keys",
                cmd.id
            );
            assert_eq!(entry["id"], cmd.id);
            assert_eq!(entry["title"], cmd.summary);
            assert!(
                entry["undo"] == "snapshot" || entry["undo"] == "none",
                "{} has a known undo kind",
                cmd.id
            );
            let params = entry["params"].as_object().expect("params object");
            let example = entry["example"].as_object().expect("example object");
            assert_eq!(example["id"], cmd.id, "example id");
            let nested = example.get("params").and_then(Value::as_object);
            let example_params: Vec<(&String, &Value)> = match nested {
                Some(values) => values.iter().collect(),
                None => example.iter().filter(|(key, _)| *key != "id").collect(),
            };
            for (name, value) in &example_params {
                let spec = params.get(*name).unwrap_or_else(|| {
                    panic!(
                        "{} example param `{name}` is missing from its schema",
                        cmd.id
                    )
                });
                check_schema_value(spec, value, &format!("{}.{name}", cmd.id));
            }
            for (name, spec) in params {
                assert!(
                    spec.get("type").and_then(Value::as_str).is_some(),
                    "{} param `{name}` needs a type",
                    cmd.id
                );
                if !example_params.iter().any(|(key, _)| *key == name) {
                    let optional = spec.get("default").is_some()
                        || spec
                            .get("description")
                            .and_then(Value::as_str)
                            .is_some_and(|text| text.contains("Optional"));
                    assert!(
                        optional,
                        "{} param `{name}` is not in the example and is not optional",
                        cmd.id
                    );
                }
                if let Some(default) = spec.get("default") {
                    check_schema_value(spec, default, &format!("{}.{name}.default", cmd.id));
                }
            }
            assert!(
                manual.contains(&format!("### `{}`", cmd.id)),
                "{} is missing from MANUAL.md",
                cmd.id
            );
            assert!(
                manual.contains(&format!("simp cmd {}", cmd.id)),
                "{} has no generated CLI line",
                cmd.id
            );
        }
        assert_eq!(entries, COMMANDS.len());
        for heading in [
            "## Agent interfaces",
            "## Concepts and coordinates",
            "## Selection model",
            "## Hair brush semantics",
            "## Limits",
            "## How to verify work",
        ] {
            assert!(manual.contains(heading), "MANUAL.md is missing {heading}");
        }
    }

    #[test]
    fn manual_documents_interface_status() {
        let manual = manual_md();
        assert!(
            manual.contains("## Agent interfaces"),
            "manual has interface status"
        );
        let compact = manual.split_whitespace().collect::<Vec<_>>().join(" ");
        let note = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            compact.contains(&note(MCP_NOTE)),
            "manual includes the MCP note"
        );
        assert!(
            compact.contains(&note(CLI_NOTE)),
            "manual includes the CLI note"
        );
        assert!(
            compact.contains(&format!("{PLUGIN_NAME}: preferred; {PLUGIN_STATUS}.")),
            "manual says the SIMP plugin is preferred and supported"
        );
        assert!(
            compact.contains(&note(PLUGIN_NOTE)),
            "manual includes the plugin note"
        );
        let interfaces = manual
            .split_once("## Agent interfaces\n")
            .and_then(|(_, rest)| rest.split_once("\n## "))
            .map(|(section, _)| section)
            .expect("agent interfaces section");
        for line in interfaces.lines() {
            assert!(
                line.chars().count() <= 78,
                "manual interface line is longer than 78 characters: {line}"
            );
            assert_eq!(
                line.matches('`').count() % 2,
                0,
                "manual interface line splits inline code: {line}"
            );
        }
        assert!(
            manual.contains("simp shot model.simp --view iso --out"),
            "manual documents the headless shot command"
        );
        assert!(
            manual.contains("simp shot --fps FPS --duration SECONDS")
                && manual.contains("frame_000000.png")
                && manual.contains(".apng")
                && manual.contains(".avi"),
            "manual documents native animation export"
        );
    }

    #[test]
    fn every_command_example_reaches_its_handler_without_a_param_error() {
        for cmd in COMMANDS {
            let entry = command_entry(cmd.id).expect("schema entry");
            let mut doc = Document::default();
            if let Err(error) = run_json(&mut doc, &entry["example"]) {
                assert!(
                    !error.starts_with("unknown command"),
                    "{} example: {error}",
                    cmd.id
                );
                assert!(
                    !error.starts_with("bad params"),
                    "{} example does not match its handler: {error}",
                    cmd.id
                );
            }
        }
        let _ = std::fs::remove_file("/tmp/simp-example.simp");
        let _ = std::fs::remove_file("/tmp/simp-example.glb");
    }

    #[test]
    fn draw_example_splits_a_cube_face_and_selects_it() {
        let mut doc = Document::default();
        run_json(
            &mut doc,
            &json!({"id": "mesh.add_primitive", "primitive": "cube", "size": 1.0}),
        )
        .expect("cube");
        let entry = command_entry("mesh.draw").expect("draw docs");
        run_json(&mut doc, &entry["example"]).expect("draw example works on a 1 m cube");
        assert_eq!(doc.mesh.face_count(), 8, "the top face splits into three");
        assert_eq!(doc.selection.faces.len(), 1, "the drawn region is selected");
    }

    #[test]
    fn draw_line_needs_close_false_and_a_nonzero_plane_normal() {
        let cube = json!({"id": "mesh.add_primitive", "primitive": "cube", "size": 1.0});
        let line = |close: Option<bool>, normal: [f32; 3]| {
            let mut call = json!({
                "id": "mesh.draw",
                "shape": "line",
                "plane_origin": [0.0, 0.5, 0.0],
                "plane_normal": normal,
                "points": [[-0.5, 0.5, 0.0], [0.5, 0.5, 0.0]]
            });
            if let Some(close) = close {
                call["close"] = json!(close);
            }
            call
        };

        let mut open = Document::default();
        run_json(&mut open, &cube).expect("cube");
        run_json(&mut open, &line(Some(false), [0.0, 1.0, 0.0]))
            .expect("open two-point line splits the top face");
        assert_eq!(open.mesh.face_count(), 7, "the top face splits in two");
        assert_eq!(
            open.selection.faces.len(),
            2,
            "the new cut faces are selected"
        );

        let mut closed = Document::default();
        run_json(&mut closed, &cube).expect("cube");
        let error = run_json(&mut closed, &line(None, [0.0, 1.0, 0.0])).unwrap_err();
        assert!(error.contains("more points"), "{error}");

        let mut zero = Document::default();
        run_json(&mut zero, &cube).expect("cube");
        let error = run_json(&mut zero, &line(Some(false), [0.0, 0.0, 0.0])).unwrap_err();
        assert!(error.contains("plane_normal is zero"), "{error}");
    }

    #[test]
    fn generator_paint_schema_accepts_bool_or_object_with_pattern_and_colour_details() {
        let entry = command_entry("mesh.generate").expect("mesh.generate schema");
        let paint = &entry["params"]["paint"];
        assert_eq!(paint["type"], "bool or object");
        let properties = paint["properties"].as_object().expect("paint properties");
        assert_eq!(properties["mode"]["enum"], json!(["pixel", "vector"]));
        let names: Vec<&str> = simp_core::generate::GeneratorPattern::ALL
            .iter()
            .map(|pattern| pattern.name())
            .collect();
        assert_eq!(properties["pattern"]["enum"], json!(names));
        assert!(
            properties["pattern"]["description"]
                .as_str()
                .is_some_and(|text| text.contains("aliases")),
            "pattern description lists accepted aliases"
        );
        let colors = &properties["colors"];
        assert_eq!(colors["type"], "object");
        assert!(
            colors["description"]
                .as_str()
                .is_some_and(|text| text.contains("leaves, trunk and fruit")),
            "colors description names example colour keys"
        );
        assert_eq!(
            colors["additionalProperties"]["pattern"],
            "^#[0-9a-fA-F]{6}$"
        );
    }

    #[test]
    fn hair_commands_have_detailed_schemas() {
        let tools = tools_json_value();
        let grow = hair_entry(&tools, "hair.grow");
        assert_eq!(grow["undo"], "snapshot");
        assert_eq!(grow["params"]["count"]["type"], "int");
        assert_eq!(grow["params"]["count"]["range"], json!([1, 1024]));
        assert_eq!(grow["params"]["count"]["default"], json!(256));
        assert_eq!(grow["example"]["id"], "hair.grow");

        let stroke = hair_entry(&tools, "hair.stroke");
        assert_eq!(stroke["undo"], "snapshot");
        assert_eq!(
            stroke["params"]["tool"]["enum"],
            json!(["comb", "clump", "trim"])
        );
        assert_eq!(stroke["params"]["radius"]["default"], json!(0.08));
        assert_eq!(stroke["params"]["radius"]["range"], json!([0.005, 1.0]));
        assert_eq!(stroke["params"]["strength"]["default"], json!(0.5));
        assert_eq!(
            stroke["params"]["falloff"]["enum"],
            json!(["smooth", "sphere", "sharp", "linear", "constant"])
        );
        assert_eq!(stroke["params"]["smooth"]["default"], json!(false));
        assert_eq!(
            stroke["params"]["symmetry"]["default"],
            json!({"x": false, "y": false, "z": false})
        );
        assert_eq!(stroke["params"]["dabs"]["type"], "object[]");
        assert_eq!(stroke["params"]["dabs"]["min_items"], json!(1));

        let set = hair_entry(&tools, "hair.set");
        assert_eq!(set["undo"], "snapshot");
        assert_eq!(set["params"]["length"]["default"], json!(0.2));
        assert_eq!(set["params"]["width"]["range"], json!([0.002, 0.05]));
        assert_eq!(set["params"]["segments"]["range"], json!([2, 8]));
        assert_eq!(set["params"]["color"]["pattern"], "^#[0-9a-fA-F]{6}$");
        assert_eq!(set["params"]["roughness"]["default"], json!(0.6));
        assert_eq!(set["params"]["count"]["range"], json!([1, 1024]));

        let clear = hair_entry(&tools, "hair.clear");
        assert_eq!(clear["params"], json!({}));
        assert_eq!(clear["undo"], "snapshot");
        assert_eq!(
            clear["preconditions"],
            json!(["hair has guides or transform keys"])
        );

        let manual = manual_md();
        for line in [
            "simp cmd hair.grow --count 256",
            "simp cmd hair.stroke ",
            "--tool \"comb\"",
            "--radius 0.2",
            "--strength 0.8",
            "--falloff \"smooth\"",
            "simp cmd hair.set ",
            "--color \"#3b2a1e\"",
            "--length 0.2",
            "simp cmd hair.clear",
        ] {
            assert!(manual.contains(line), "MANUAL.md is missing `{line}`");
        }
    }

    #[test]
    fn checked_in_docs_match_generated_output() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let tools = std::fs::read_to_string(root.join("docs/ai/TOOLS.json"))
            .expect("docs/ai/TOOLS.json exists");
        assert_eq!(tools, tools_json(), "TOOLS.json is stale; run `simp docs`");
        let manual = std::fs::read_to_string(root.join("docs/ai/MANUAL.md"))
            .expect("docs/ai/MANUAL.md exists");
        assert_eq!(manual, manual_md(), "MANUAL.md is stale; run `simp docs`");
    }

    #[test]
    fn hair_recipe_grows_and_combs_hair_on_a_sphere() {
        let markdown = recipe_markdown();
        let block: Value = serde_json::from_str(recipe_block(markdown)).expect("recipe JSON block");
        let file: Value = serde_json::from_str(recipe_json()).expect("recipe JSON file");
        assert_eq!(block, file, "recipe markdown and JSON must match");
        let calls = file["commands"].as_array().expect("recipe commands");
        assert!(
            calls
                .iter()
                .any(|call| call["id"] == "mesh.add_primitive" && call["primitive"] == "icosphere"),
            "recipe builds a sphere"
        );
        assert!(calls.iter().any(|call| call["id"] == "hair.grow"));
        assert!(
            calls
                .iter()
                .any(|call| call["id"] == "hair.stroke" && call["tool"] == "comb")
        );

        let mut doc = Document::default();
        let mut grown = None;
        for call in calls {
            let id = call["id"].as_str().expect("command id");
            run_json(&mut doc, call).unwrap_or_else(|error| panic!("{id}: {error}"));
            if id == "hair.grow" {
                grown = Some(doc.hair.clone());
            }
            if id == "hair.stroke" {
                let before = grown.as_ref().expect("Grow runs before the comb stroke");
                assert_eq!(doc.hair.guide_count(), before.guide_count());
                assert_eq!(doc.hair.settings(), before.settings());
                for (old, new) in before.guides().iter().zip(doc.hair.guides()) {
                    assert!(
                        old.root().distance(new.root()) < 1e-5,
                        "the comb stroke must keep every root fixed"
                    );
                }
                assert_ne!(doc.hair, *before, "the comb stroke must move some hair");
                assert!(
                    old_parts_moved(before, &doc.hair),
                    "the comb stroke must move guide points"
                );
            }
        }
        assert_eq!(doc.hair.guide_count(), 96);
        assert_eq!(doc.hair.settings().segments, 5);
        assert_eq!(doc.hair.triangle_count(), 96 * 5 * 2);
        assert!(simp_core::mesh::validate::check(&doc.mesh).is_ok());
    }

    #[test]
    fn recipes_01_to_09_match_their_json_and_run_check_clean() {
        const NAMES: [&str; 9] = [
            "01-block-out-a-chair",
            "02-smooth-a-hard-edge",
            "03-paint-wood-in-4-strokes",
            "04-export-for-bevy",
            "05-fix-non-manifold",
            "06-fine-detail-without-polygons",
            "07-export-an-imposter-card",
            "08-draw-and-pull-a-window",
            "09-rig-and-walk",
        ];
        for name in NAMES {
            let (markdown, json_text) = match name {
                "01-block-out-a-chair" => (
                    include_str!("../../../docs/ai/RECIPES/01-block-out-a-chair.md"),
                    include_str!("../../../docs/ai/RECIPES/01-block-out-a-chair.json"),
                ),
                "02-smooth-a-hard-edge" => (
                    include_str!("../../../docs/ai/RECIPES/02-smooth-a-hard-edge.md"),
                    include_str!("../../../docs/ai/RECIPES/02-smooth-a-hard-edge.json"),
                ),
                "03-paint-wood-in-4-strokes" => (
                    include_str!("../../../docs/ai/RECIPES/03-paint-wood-in-4-strokes.md"),
                    include_str!("../../../docs/ai/RECIPES/03-paint-wood-in-4-strokes.json"),
                ),
                "04-export-for-bevy" => (
                    include_str!("../../../docs/ai/RECIPES/04-export-for-bevy.md"),
                    include_str!("../../../docs/ai/RECIPES/04-export-for-bevy.json"),
                ),
                "05-fix-non-manifold" => (
                    include_str!("../../../docs/ai/RECIPES/05-fix-non-manifold.md"),
                    include_str!("../../../docs/ai/RECIPES/05-fix-non-manifold.json"),
                ),
                "06-fine-detail-without-polygons" => (
                    include_str!("../../../docs/ai/RECIPES/06-fine-detail-without-polygons.md"),
                    include_str!("../../../docs/ai/RECIPES/06-fine-detail-without-polygons.json"),
                ),
                "07-export-an-imposter-card" => (
                    include_str!("../../../docs/ai/RECIPES/07-export-an-imposter-card.md"),
                    include_str!("../../../docs/ai/RECIPES/07-export-an-imposter-card.json"),
                ),
                "08-draw-and-pull-a-window" => (
                    include_str!("../../../docs/ai/RECIPES/08-draw-and-pull-a-window.md"),
                    include_str!("../../../docs/ai/RECIPES/08-draw-and-pull-a-window.json"),
                ),
                "09-rig-and-walk" => (
                    include_str!("../../../docs/ai/RECIPES/09-rig-and-walk.md"),
                    include_str!("../../../docs/ai/RECIPES/09-rig-and-walk.json"),
                ),
                _ => unreachable!(),
            };
            let block: Value =
                serde_json::from_str(recipe_block(markdown)).expect("recipe JSON block");
            let file: Value = serde_json::from_str(json_text).expect("recipe JSON file");
            assert_eq!(block, file, "{name}: markdown and JSON must match");
            let calls = file["commands"].as_array().expect("recipe commands");
            let mut doc = Document::default();
            let mut seam_before_weld = None;
            let mut strokes = 0;
            let mut pose_at_zero = None;
            for call in calls {
                let id = call["id"].as_str().expect("command id");
                run_json(&mut doc, call).unwrap_or_else(|error| panic!("{name} {id}: {error}"));
                if id == "paint.stroke" {
                    strokes += 1;
                }
                if name == "05-fix-non-manifold" && id == "mesh.draw" {
                    let report = check_document(&doc);
                    assert!(
                        report.boundary_edges > 0,
                        "05: separate draw leaves an open seam to weld"
                    );
                    assert_eq!(report.non_manifold_edges, 0, "05: seam is an open border");
                    seam_before_weld = Some(report.boundary_edges);
                }
                if name == "09-rig-and-walk" && id == "anim.add_preset" {
                    pose_at_zero = Some(doc.pose.clone());
                }
            }
            let report = check_document(&doc);
            assert!(report.ok, "{name}: {:?}", report.problems);
            match name {
                "01-block-out-a-chair" => assert_eq!(report.faces, 60, "01 chair faces"),
                "02-smooth-a-hard-edge" => assert_eq!(report.faces, 114, "02 beveled cube faces"),
                "03-paint-wood-in-4-strokes" => {
                    assert_eq!(strokes, 4, "03 has four grain strokes");
                    assert_eq!(report.paint_resolution, 256);
                    assert!(report.paint_layers >= 2);
                    assert_eq!(report.paint_uv_problems, 0);
                    assert_eq!(report.mesh_triangles, 12, "paint keeps the cube mesh");
                }
                "04-export-for-bevy" => {
                    assert_eq!(report.paint_resolution, 256);
                    let bytes = std::fs::read("/tmp/simp-recipe-04-bevy.glb").expect("04 GLB");
                    assert!(bytes.starts_with(b"glTF"), "04 exports binary glTF");
                    assert!(bytes.len() > 100);
                    let _ = std::fs::remove_file("/tmp/simp-recipe-04-bevy.glb");
                }
                "05-fix-non-manifold" => {
                    assert_eq!(seam_before_weld, Some(8), "05 seam before welding");
                    assert_eq!(report.boundary_edges, 0, "05 weld closes the seam");
                    assert_eq!(report.non_manifold_edges, 0);
                    assert_eq!(report.verts, 14);
                }
                "06-fine-detail-without-polygons" => {
                    assert_eq!(report.mesh_triangles, 12, "06 detail stays in paint");
                    assert_eq!(report.paint_resolution, 256);
                    assert!(report.paint_layers >= 2);
                    assert_eq!(report.paint_uv_problems, 0);
                }
                "07-export-an-imposter-card" => {
                    assert!(
                        markdown.contains("simp check /tmp/mushroom.simp --card --json"),
                        "07 runs the default card gate check"
                    );
                    assert!(
                        !markdown.contains("simp check /tmp/mushroom.simp --json"),
                        "07 does not fall back to the basic check"
                    );
                    let dir = Path::new("/tmp/simp-recipe-07-card");
                    for file in [
                        "albedo.png",
                        "normal_depth.png",
                        "impostor.json",
                        "impostor.wgsl",
                        "impostor.wesl",
                        "README.md",
                        "bevy_impostor/Cargo.toml",
                        "bevy_impostor/src/main.rs",
                    ] {
                        let path = dir.join(file);
                        assert!(
                            std::fs::metadata(&path).is_ok_and(|meta| meta.len() > 0),
                            "07 card file {file} exists and is not empty"
                        );
                    }
                    let _ = std::fs::remove_dir_all(dir);
                }
                "08-draw-and-pull-a-window" => assert_eq!(report.faces, 20, "08 window faces"),
                "09-rig-and-walk" => {
                    assert_eq!(report.rig_bones, 12, "09 walk rig bones");
                    assert_eq!(report.rig_problems, 0);
                    assert_eq!(report.rig_unweighted_vertices, 0);
                    assert!(report.mesh_triangles > 400, "09 uses the high-poly biped");
                    let zero = pose_at_zero.expect("09 applies the walk preset at t = 0");
                    assert_ne!(doc.pose, zero, "09 evaluate at 0.5 s poses the rig");
                    assert!(!doc.animation.is_empty(), "09 keeps the walk key paths");
                }
                _ => unreachable!(),
            }
        }
    }

    fn old_parts_moved(before: &simp_core::Hair, after: &simp_core::Hair) -> bool {
        before
            .guides()
            .iter()
            .zip(after.guides())
            .any(|(old, new)| {
                old.points
                    .iter()
                    .zip(&new.points)
                    .any(|(a, b)| a.distance(*b) > 1e-5)
            })
    }
}
