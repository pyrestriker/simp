#!/usr/bin/env python3
"""Check that the web build and Freebuff Sites manifest can be deployed."""

import datetime
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST_NAMES = ("freebuff-site.json", "sites.manifest.json", "deploy.json")
MANIFEST_FIELDS = {
    "entrypoint",
    "compatibilityDate",
    "modules",
    "compatibilityFlags",
    "assetsDirectory",
    "spa",
    "runtime",
    "realtime",
    "cache",
}
MODULE_TYPES = {"esm", "text", "wasm"}
MODULE_EXTENSIONS = {".js", ".mjs", ".txt", ".json", ".html", ".wasm"}
ASSET_CONFIGS = {"/_headers", "/_redirects"}
MAX_ASSETS = 20_000
MAX_ASSET_BYTES = 25 * 1024 * 1024
MAX_INLINE_BYTES = 32 * 1024 * 1024
MAX_DEPTH = 20
UNSAFE_NAME = re.compile(r"\.(?:pem|key|p12|pfx|map)$", re.IGNORECASE)
CACHE_KEY = re.compile(
    r"^incremental-cache/[A-Za-z0-9_-]{1,200}/[a-f0-9]{64}\.(?:cache|fetch)$"
)
REQUIRED_ASSETS = (
    "index.html",
    "style.css",
    "index.js",
    "pkg/simp_app.js",
    "pkg/simp_app_bg.wasm",
)


def unsafe_part(part):
    return part.startswith(".") or part == "node_modules" or UNSAFE_NAME.search(part)


def check_relative_path(value):
    if not isinstance(value, str) or not value or Path(value).is_absolute():
        return None
    path = Path(value)
    if any(unsafe_part(part) for part in path.parts):
        return None
    resolved = (ROOT / path).resolve()
    try:
        resolved.relative_to(ROOT)
    except ValueError:
        return None
    return resolved


def check_manifest_schema(manifest, errors):
    unknown = sorted(set(manifest) - MANIFEST_FIELDS)
    if unknown:
        errors.append(f"unknown manifest field(s): {', '.join(unknown)}")
    for field in ("entrypoint", "compatibilityDate"):
        if not isinstance(manifest.get(field), str) or not manifest[field]:
            errors.append(f"{field} must be a non-empty string")
    date = manifest.get("compatibilityDate")
    if isinstance(date, str) and date:
        if not re.fullmatch(r"\d{4}-\d{2}-\d{2}", date):
            errors.append("compatibilityDate must be YYYY-MM-DD")
        else:
            try:
                datetime.date.fromisoformat(date)
            except ValueError:
                errors.append("compatibilityDate must be a valid date")
    if "compatibilityFlags" in manifest and (
        not isinstance(manifest["compatibilityFlags"], list)
        or not all(isinstance(flag, str) for flag in manifest["compatibilityFlags"])
    ):
        errors.append("compatibilityFlags must be an array of strings")
    if "spa" in manifest and not isinstance(manifest["spa"], bool):
        errors.append("spa must be true or false")
    if "runtime" in manifest and manifest["runtime"] != "opennext":
        errors.append('runtime must be "opennext" when present')
    if "realtime" in manifest and manifest["realtime"] is not True:
        errors.append("realtime must be true when present")
    if "cache" in manifest:
        cache = manifest["cache"]
        if manifest.get("runtime") != "opennext":
            errors.append("cache requires runtime to be opennext")
        if not isinstance(cache, list) or len(cache) > 1000:
            errors.append("cache must be an array of at most 1000 entries")
        else:
            for entry in cache:
                if (
                    not isinstance(entry, dict)
                    or set(entry) != {"key", "path"}
                    or not isinstance(entry.get("key"), str)
                    or not CACHE_KEY.fullmatch(entry["key"])
                    or not isinstance(entry.get("path"), str)
                ):
                    errors.append("cache entries need a valid key and path")


def main():
    global ROOT
    args = sys.argv[1:]
    if args:
        if len(args) != 2 or args[0] != "--root":
            print("usage: check-web-deploy.py [--root DIR]", file=sys.stderr)
            return 2
        ROOT = Path(args[1]).resolve()
    errors = []
    manifest_name = next(
        (name for name in MANIFEST_NAMES if (ROOT / name).is_file()), None
    )
    if manifest_name is None:
        print(
            "error: no site manifest at the project root "
            "(expected freebuff-site.json)",
            file=sys.stderr,
        )
        return 1
    manifest_path = ROOT / manifest_name
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as error:
        print(f"error: cannot read {manifest_name}: {error}", file=sys.stderr)
        return 1
    if not isinstance(manifest, dict):
        print(f"error: {manifest_name} must be a JSON object", file=sys.stderr)
        return 1
    check_manifest_schema(manifest, errors)

    entrypoint = manifest.get("entrypoint")
    modules = manifest.get("modules")
    if not isinstance(modules, list) or not (1 <= len(modules) <= 100):
        errors.append("modules must contain 1 to 100 entries")
        modules = []
    inline_bytes = 0
    esm_entry = False
    for index, module in enumerate(modules):
        if not isinstance(module, dict) or set(module) != {"name", "type", "path"}:
            errors.append(f"modules[{index}] must have name, type and path")
            continue
        name, kind, value = module["name"], module["type"], module["path"]
        if not isinstance(name, str) or not name:
            errors.append(f"modules[{index}].name must be a non-empty string")
            continue
        if kind not in MODULE_TYPES:
            errors.append(f"modules[{index}].type must be esm, text or wasm")
            continue
        path = check_relative_path(value)
        if path is None or path.suffix not in MODULE_EXTENSIONS:
            errors.append(f"modules[{index}].path must be a public module file")
            continue
        if not path.is_file():
            errors.append(f"module {name} is missing: {value}")
            continue
        data = path.read_bytes()
        inline_bytes += len(data)
        if kind == "esm" and name == entrypoint:
            esm_entry = True
            script = re.sub(r"/\*.*?\*/", "", data.decode("utf-8"), flags=re.S)
            script = re.sub(r"//[^\n]*", "", script)
            if not re.search(
                r"env\s*\.\s*ASSETS\s*\.\s*fetch\s*\(\s*request\s*\)", script
            ):
                errors.append(
                    f"worker module {value} must call env.ASSETS.fetch(request)"
                )
    if entrypoint and not esm_entry:
        errors.append("entrypoint must match an esm module name in modules")

    assets_value = manifest.get("assetsDirectory")
    assets = {}
    if not isinstance(assets_value, str) or not assets_value:
        errors.append("assetsDirectory must name the built website folder")
    else:
        assets_dir = check_relative_path(assets_value)
        if assets_dir is None:
            errors.append(
                "assetsDirectory must be a public relative folder in the project"
            )
        elif not assets_dir.is_dir():
            errors.append(
                f"assetsDirectory is missing: {assets_value}; run packaging/build-web.sh"
            )
        else:
            stack = [(assets_dir, "", 0)]
            while stack:
                folder, prefix, depth = stack.pop()
                if depth > MAX_DEPTH:
                    errors.append(f"asset folder is nested too deeply: /{prefix}")
                    continue
                for entry in sorted(folder.iterdir(), key=lambda item: item.name):
                    asset_path = f"{prefix}/{entry.name}"
                    if entry.is_symlink() or unsafe_part(entry.name):
                        errors.append(f"asset must be public and not a link: {asset_path}")
                        continue
                    if entry.is_dir():
                        stack.append((entry, asset_path, depth + 1))
                    elif not entry.is_file():
                        errors.append(f"asset is not a regular file: {asset_path}")
                    elif len(assets) >= MAX_ASSETS:
                        errors.append("site contains more than 20,000 files")
                    else:
                        size = entry.stat().st_size
                        if asset_path in ASSET_CONFIGS:
                            inline_bytes += size
                        elif size > MAX_ASSET_BYTES:
                            errors.append(f"asset exceeds 25 MiB: {asset_path}")
                        assets[asset_path] = entry
            for needed in REQUIRED_ASSETS:
                if f"/{needed}" not in assets:
                    errors.append(f"built site is missing {needed}")
            snippets = assets_dir / "pkg" / "snippets"
            if not snippets.is_dir() or not any(
                path.is_file() for path in snippets.rglob("*")
            ):
                errors.append("built site is missing pkg/snippets files")
            html = assets["/index.html"].read_text(encoding="utf-8") if "/index.html" in assets else ""
            for snippet in ('src="index.js"', 'href="style.css"'):
                if html and snippet not in html:
                    errors.append(f"index.html must load {snippet}")
            if "/index.js" in assets:
                script = assets["/index.js"].read_text(encoding="utf-8")
                if 'from "./pkg/simp_app.js"' not in script:
                    errors.append("index.js must import ./pkg/simp_app.js")
            wasm = assets.get("/pkg/simp_app_bg.wasm")
            if wasm is not None and wasm.read_bytes()[:4] != b"\x00asm":
                errors.append("pkg/simp_app_bg.wasm is not a WebAssembly module")
            if "/_headers" in assets:
                rule_seen = False
                in_rule = False
                for number, raw in enumerate(
                    assets["/_headers"].read_text(encoding="utf-8").splitlines(), 1
                ):
                    line = raw.strip()
                    if not line or line.startswith("#"):
                        continue
                    if line.startswith("/"):
                        rule_seen = in_rule = True
                    elif not in_rule or ":" not in line or not re.fullmatch(
                        r"[A-Za-z0-9-]+", line.split(":", 1)[0].strip()
                    ):
                        errors.append(f"_headers line {number} is invalid")
                if not rule_seen:
                    errors.append("_headers must have a path rule")
    if inline_bytes > MAX_INLINE_BYTES:
        errors.append("worker code and inline config exceed 32 MiB")

    if errors:
        for error in errors:
            print(f"error: {error}", file=sys.stderr)
        return 1
    total = sum(path.stat().st_size for path in assets.values())
    print(
        f"ok: {manifest_name} deploys {len(assets)} public files "
        f"({total / (1024 * 1024):.2f} MiB) through {entrypoint}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
