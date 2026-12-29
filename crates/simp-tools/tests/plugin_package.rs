use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

const PLUGIN_SCHEMA: &str = "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json";
const MCP_SCHEMA: &str = "https://agent-plugins.org/schemas/1.0.0/mcp.schema.json";

fn simp_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_json(path: &Path) -> Value {
    let text = fs::read_to_string(path).unwrap_or_else(|error| {
        panic!("cannot read {}: {error}", path.display());
    });
    serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("invalid JSON in {}: {error}", path.display()))
}

fn files_under(root: &Path) -> BTreeSet<PathBuf> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeSet<PathBuf>) {
        for entry in fs::read_dir(dir).unwrap_or_else(|error| {
            panic!("cannot list {}: {error}", dir.display());
        }) {
            let path = entry.expect("directory entry").path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.insert(
                    path.strip_prefix(root)
                        .expect("relative path")
                        .to_path_buf(),
                );
            }
        }
    }
    let mut out = BTreeSet::new();
    walk(root, root, &mut out);
    out
}

#[test]
fn plugin_manifests_are_portable_and_have_client_compatibility_files() {
    let root = simp_root();
    let plugin = root.join("plugins/simp");
    let version = env!("CARGO_PKG_VERSION");

    let manifest = read_json(&plugin.join("plugin.json"));
    assert_eq!(manifest["$schema"], PLUGIN_SCHEMA);
    assert_eq!(manifest["name"], "simp");
    assert_eq!(manifest["version"], version);
    let description = manifest["description"].as_str().expect("description");
    assert!(description.contains("SIMP"));
    assert!(
        manifest["keywords"]
            .as_array()
            .is_some_and(|keywords| !keywords.is_empty())
    );
    let allowed_manifest_keys = [
        "$schema",
        "name",
        "version",
        "description",
        "author",
        "homepage",
        "repository",
        "license",
        "keywords",
        "extensions",
    ];
    for key in manifest.as_object().expect("manifest object").keys() {
        assert!(
            allowed_manifest_keys.contains(&key.as_str()),
            "unexpected Agent Plugins 1.0 manifest field `{key}`"
        );
    }

    let mcp = read_json(&plugin.join("mcp.json"));
    assert_eq!(mcp["$schema"], MCP_SCHEMA);
    assert_eq!(
        mcp.as_object()
            .expect("mcp object")
            .keys()
            .collect::<Vec<_>>(),
        vec!["$schema", "mcpServers"]
    );
    let server = &mcp["mcpServers"]["simp"];
    assert_eq!(server["type"], "stdio");
    assert_eq!(server["command"], "simp");
    assert_eq!(server["args"], serde_json::json!(["mcp"]));
    assert!(server.get("cwd").is_none());

    let dot_mcp = read_json(&plugin.join(".mcp.json"));
    let compat = &dot_mcp["mcpServers"]["simp"];
    assert_eq!(compat["command"], "simp");
    assert_eq!(compat["args"], serde_json::json!(["mcp"]));
    assert!(dot_mcp.get("$schema").is_none());

    let claude = read_json(&plugin.join(".claude-plugin/plugin.json"));
    assert_eq!(claude["name"], "simp");
    assert_eq!(claude["displayName"], "SIMP");
    assert_eq!(claude["version"], version);
    for key in ["description", "author", "license", "keywords"] {
        assert_eq!(
            claude[key], manifest[key],
            ".claude-plugin/plugin.json {key} must match the portable manifest"
        );
    }
    let claude_keys = [
        "name",
        "displayName",
        "version",
        "description",
        "author",
        "license",
        "keywords",
    ];
    for key in claude.as_object().expect("Claude manifest object").keys() {
        assert!(
            claude_keys.contains(&key.as_str()),
            "unexpected Claude manifest field `{key}`"
        );
    }
    assert!(plugin.join("skills/simp/SKILL.md").is_file());
    assert!(plugin.join(".mcp.json").is_file());

    let claude_market = read_json(&root.join(".claude-plugin/marketplace.json"));
    assert_eq!(claude_market["name"], "simp");
    assert_eq!(claude_market["plugins"][0]["name"], "simp");
    assert_eq!(
        claude_market["plugins"][0]["description"], description,
        "Claude marketplace description must match the portable manifest"
    );
    assert_eq!(
        claude_market["plugins"][0]["source"], "./plugins/simp",
        "Claude marketplace source must stay relative to the SIMP root"
    );

    let codex_market = read_json(&root.join(".agents/plugins/marketplace.json"));
    assert_eq!(codex_market["name"], "simp");
    assert_eq!(codex_market["plugins"][0]["name"], "simp");
    assert_eq!(codex_market["plugins"][0]["source"]["source"], "local");
    assert_eq!(
        codex_market["plugins"][0]["source"]["path"],
        "./plugins/simp"
    );
    assert_eq!(
        codex_market["plugins"][0]["policy"]["installation"],
        "AVAILABLE"
    );
}

#[test]
fn bundled_skill_and_references_match_simp_sources() {
    let root = simp_root();
    let skill = fs::read_to_string(root.join("skills/simp/SKILL.md")).expect("source skill");
    let bundled = fs::read_to_string(root.join("plugins/simp/skills/simp/SKILL.md"))
        .expect("bundled plugin skill");
    assert_eq!(
        bundled, skill,
        "plugin skill is stale; run ./packaging/sync-plugin.sh"
    );
    assert!(skill.starts_with("---\nname: simp\ndescription: "));
    assert!(skill.contains("references/TOOLS.json"));
    assert!(skill.contains("references/MANUAL.md"));
    assert!(skill.contains("references/CHECKS.md"));
    assert!(!skill.contains("pending completion"));
    assert!(!skill.contains("until the plugin ships"));
    assert!(!skill.contains("in this project"));

    let tools = read_json(&root.join("docs/ai/TOOLS.json"));
    let command_count = tools["commands"]
        .as_array()
        .expect("commands array in TOOLS.json")
        .len();
    assert!(
        skill.contains(&format!("registry ({command_count} commands)")),
        "skill command count does not match docs/ai/TOOLS.json ({command_count} commands)"
    );

    let docs = root.join("docs/ai");
    let references = root.join("plugins/simp/skills/simp/references");
    let docs_files = files_under(&docs);
    let reference_files = files_under(&references);
    assert_eq!(
        reference_files, docs_files,
        "plugin references are stale; run ./packaging/sync-plugin.sh"
    );
    for relative in docs_files {
        assert_eq!(
            fs::read(references.join(&relative)).expect("plugin reference"),
            fs::read(docs.join(&relative)).expect("source doc"),
            "plugin reference {} differs from docs/ai; run ./packaging/sync-plugin.sh",
            relative.display()
        );
    }
    for required in [
        "TOOLS.json",
        "MANUAL.md",
        "CHECKS.md",
        "RECIPES/01-block-out-a-chair.json",
        "RECIPES/10-grow-and-comb-hair.md",
    ] {
        assert!(
            references.join(required).is_file(),
            "plugin reference {required} is missing"
        );
    }
    for recipe in reference_files.iter().filter(|path| {
        path.starts_with("RECIPES") && path.extension().is_some_and(|ext| ext == "md")
    }) {
        let text = fs::read_to_string(references.join(recipe)).expect("recipe markdown");
        let script = recipe
            .file_name()
            .expect("recipe file name")
            .to_string_lossy();
        let script = script.replace(".md", ".json");
        assert!(
            text.contains(&format!("simp run {script}")),
            "bundled recipe {} does not run with `simp` on PATH",
            recipe.display()
        );
        assert!(
            !text.contains("./target/debug/simp"),
            "bundled recipe {} uses a checkout-only binary path",
            recipe.display()
        );
        assert!(
            !text.contains("pending completion"),
            "bundled recipe {} has stale plugin status",
            recipe.display()
        );
    }
}

#[test]
fn copied_project_layout_resolves_manifests_skill_and_references() {
    let root = simp_root();
    let plugin = root.join("plugins/simp");
    let project =
        std::env::temp_dir().join(format!("simp-plugin-copy-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&project);
    let copied = project.join(".claude/skills/simp");
    for relative in files_under(&plugin) {
        let target = copied.join(&relative);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).expect("create copied plugin directory");
        }
        fs::copy(plugin.join(&relative), &target).expect("copy plugin file");
    }

    assert_eq!(read_json(&copied.join("plugin.json"))["name"], "simp");
    assert_eq!(
        read_json(&copied.join(".claude-plugin/plugin.json"))["name"],
        "simp"
    );
    assert_eq!(
        read_json(&copied.join(".mcp.json"))["mcpServers"]["simp"]["command"],
        "simp"
    );
    assert_eq!(
        read_json(&copied.join("mcp.json"))["mcpServers"]["simp"]["type"],
        "stdio"
    );
    let skill = fs::read_to_string(copied.join("skills/simp/SKILL.md")).expect("copied skill");
    assert!(skill.contains("references/TOOLS.json"));
    assert!(copied.join("skills/simp/references/TOOLS.json").is_file());
    assert!(copied.join("skills/simp/references/CHECKS.md").is_file());

    fs::remove_dir_all(&project).expect("remove temp project");
}
