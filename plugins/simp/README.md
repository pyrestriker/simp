# SIMP agent plugin

Portable [Agent Plugins 1.0](https://agent-plugins.org) package for SIMP
(Simple Integrated Modeling Program). The folder is self-contained and has no
project-specific paths. Copy it into a project or client plugin folder to give
an AI agent the SIMP modelling skill, bundled AI docs and SIMP's MCP tools.

The only runtime requirement is the `simp` binary on `PATH` (`simp --version`).
The plugin starts the MCP server with `simp mcp`. Codex, Cursor, Grok Build and
other Agent Plugins 1.0 clients read the portable root `plugin.json`, `skills/`
and `mcp.json` directly. Claude Code uses the `.claude-plugin/plugin.json`,
`skills/` and `.mcp.json` in the same folder.

## Contents

- `plugin.json` — portable Agent Plugins 1.0 manifest.
- `mcp.json` — portable stdio MCP server config for `simp mcp`.
- `skills/simp/SKILL.md` — Agent Skill; `skills/simp/references/` holds bundled
  copies of `TOOLS.json`, `MANUAL.md`, `CHECKS.md` and `RECIPES/01`–`10`.
- `.claude-plugin/plugin.json`, `.mcp.json` — Claude Code manifest and config.

## Install it for a project

Copy the folder for the client you use. `<SIMP>` below is the path to the SIMP
directory; `<PROJECT>` is the project that will use the plugin.

### Claude Code

Copy the plugin folder into the project's skills directory. Claude Code loads
it as a skills-directory plugin with the plugin's skill namespace
(`/simp:simp`):

```sh
mkdir -p <PROJECT>/.claude/skills
cp -R <SIMP>/plugins/simp <PROJECT>/.claude/skills/simp
```

Do not symlink `<SIMP>/plugins/simp` there. A symlinked folder loads the skill,
but Claude Code rejects `.mcp.json` because the link resolves outside the
project, so the SIMP MCP tools do not appear.

Load it in place for one session with
`claude --plugin-dir <SIMP>/plugins/simp`, or install it from the SIMP
marketplace with `claude plugin marketplace add <SIMP>` and
`claude plugin install simp@simp`. Project plugins load after the normal
workspace trust check. Claude Code reads `.claude-plugin/plugin.json`,
`skills/` and `.mcp.json` from the folder.

### Codex

For Codex, copy the plugin folder into the project so the local marketplace
source stays inside the marketplace root (a symlink that resolves outside it
may be rejected by the containment check):

```sh
mkdir -p <PROJECT>/.agents/plugins <PROJECT>/plugins
cp -R <SIMP>/plugins/simp <PROJECT>/plugins/simp
```

Copy the SIMP repository marketplace file to
`<PROJECT>/.agents/plugins/marketplace.json` (it points at `./plugins/simp`):

```sh
cp <SIMP>/.agents/plugins/marketplace.json <PROJECT>/.agents/plugins/marketplace.json
```

Enable it in `<PROJECT>/.codex/config.toml`:

```toml
[plugins."simp@simp"]
enabled = true
```

Restart ChatGPT or Codex and check that SIMP appears in the plugin list. If the
client does not find the project marketplace, register it with
`codex plugin marketplace add <PROJECT>`.

### Cursor / Grok Build

Cursor and Grok Build load Agent Plugins from `~/.cursor/plugins/local/`.
Copy the plugin folder there; external symlinks are rejected, so keep the real
folder inside that directory if you link:

```sh
mkdir -p ~/.cursor/plugins/local
cp -R <SIMP>/plugins/simp ~/.cursor/plugins/local/simp
```

Restart Cursor / Grok Build or run **Developer: Reload Window**, then open
**Customize** and check that the SIMP skill and MCP server are listed. On
Teams or Enterprise, an admin must allow local plugin imports.

The Grok Build TUI (`grok`) loads plugins from `.grok/plugins/` or
`~/.grok/plugins/`, or for one session from `--plugin-dir`:

```sh
grok --plugin-dir <SIMP>/plugins/simp
```

### Other Agent Plugins clients

Point the client's plugin directory at `plugins/simp` or a link to it.

## Marketplace files in the SIMP directory

The SIMP root also carries marketplace manifests that point at `./plugins/simp`:

- `.claude-plugin/marketplace.json` — add with
  `claude plugin marketplace add <SIMP>`, then
  `claude plugin install simp@simp`
- `.agents/plugins/marketplace.json` — Codex repository marketplace for SIMP

## Requirements and overrides

- Use a current `simp` build: an older binary composites GPU paint wrongly on
  the OpenGL backend. The fix is in the `simp` binary, not in the plugin files:
  use the AppImage rebuilt on 2026-12-28 16:51 (sha256
  `3160471f…f5693ba`) or a newer source build.
- Use a source build (`cargo build --release -p simp-app --offline`, then put
  `target/release` on `PATH`) or link the built AppImage as `simp`:

  ```sh
  mkdir -p "$HOME/.local/bin"
  ln -s <SIMP>/dist/SIMP-0.1.0-x86_64.AppImage "$HOME/.local/bin/simp"
  ```

  If FUSE is not available for the AppImage, set
  `APPIMAGE_EXTRACT_AND_RUN=1` in the environment (or add
  `"env": {"APPIMAGE_EXTRACT_AND_RUN": "1"}` to the `simp` server entries in
  `mcp.json` and `.mcp.json`).
- If `simp` is not on `PATH`, add its directory (or an AppImage symlink) to
  `PATH` before starting the client. Keep `"command": "simp"` in `mcp.json`
  and `.mcp.json`: Agent Plugins 1.0 allows only a bare executable name or a
  `./` path inside the plugin root there, so an absolute path is invalid.
- The bundled references are synced from the SIMP tree by
  `packaging/sync-plugin.sh`; `packaging/sync-plugin.sh --check` checks drift.
- No network access is needed at run time.

## Check it

```sh
simp --version
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' | simp mcp
```
