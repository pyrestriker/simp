#!/usr/bin/env python3
"""Focused tests for the web deployment checker."""

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

CHECK = Path(__file__).resolve().with_name("check-web-deploy.py")


class WebDeployCheckTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        (self.root / "packaging").mkdir()
        (self.root / "packaging" / "web-worker.js").write_text(
            "export default {\n"
            "  fetch(request, env) {\n"
            "    return env.ASSETS.fetch(request);\n"
            "  },\n"
            "};\n",
            encoding="utf-8",
        )
        self.manifest = {
            "entrypoint": "worker.js",
            "compatibilityDate": "2026-10-01",
            "modules": [
                {
                    "name": "worker.js",
                    "type": "esm",
                    "path": "packaging/web-worker.js",
                }
            ],
            "assetsDirectory": "dist/web",
            "spa": False,
        }
        self.write_manifest()
        web = self.root / "dist" / "web"
        (web / "pkg" / "snippets" / "inline").mkdir(parents=True)
        (web / "index.html").write_text(
            '<link rel="stylesheet" href="style.css">'
            '<script type="module" src="index.js"></script>\n',
            encoding="utf-8",
        )
        (web / "style.css").write_text("body {}\n", encoding="utf-8")
        (web / "index.js").write_text(
            'import init from "./pkg/simp_app.js";\n', encoding="utf-8"
        )
        (web / "_headers").write_text(
            "/*\n  X-Content-Type-Options: nosniff\n", encoding="utf-8"
        )
        (web / "pkg" / "simp_app.js").write_text("export default 1;\n", encoding="utf-8")
        (web / "pkg" / "simp_app_bg.wasm").write_bytes(b"\x00asm\x01\x00\x00\x00")
        (web / "pkg" / "snippets" / "inline" / "inline0.js").write_text(
            "export {};\n", encoding="utf-8"
        )

    def write_manifest(self):
        (self.root / "freebuff-site.json").write_text(
            json.dumps(self.manifest), encoding="utf-8"
        )

    def run_check(self):
        return subprocess.run(
            [sys.executable, str(CHECK), "--root", str(self.root)],
            capture_output=True,
            text=True,
        )

    def test_valid_site_passes(self):
        result = self.run_check()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("ok: freebuff-site.json deploys 7 public files", result.stdout)

    def test_entrypoint_mismatch_fails(self):
        self.manifest["entrypoint"] = "missing.js"
        self.write_manifest()
        result = self.run_check()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("entrypoint must match", result.stderr)

    def test_comment_does_not_satisfy_worker_check(self):
        (self.root / "packaging" / "web-worker.js").write_text(
            "// env.ASSETS.fetch(request)\n"
            "export default { fetch() { return new Response('x'); } };\n",
            encoding="utf-8",
        )
        result = self.run_check()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("must call env.ASSETS.fetch(request)", result.stderr)

    def test_missing_asset_and_private_file_fail(self):
        web = self.root / "dist" / "web"
        (web / "pkg" / "simp_app_bg.wasm").unlink()
        (web / "debug.js.map").write_text("{}", encoding="utf-8")
        result = self.run_check()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("built site is missing pkg/simp_app_bg.wasm", result.stderr)
        self.assertIn("asset must be public and not a link: /debug.js.map", result.stderr)

    def test_bad_headers_and_manifest_fields_fail(self):
        self.manifest["spa"] = "no"
        self.manifest["cache"] = [{"key": "bad", "path": "x.json"}]
        self.write_manifest()
        (self.root / "dist" / "web" / "_headers").write_text("not a rule\n", encoding="utf-8")
        result = self.run_check()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("spa must be true or false", result.stderr)
        self.assertIn("cache requires runtime to be opennext", result.stderr)
        self.assertIn("_headers line 1 is invalid", result.stderr)

    def test_oversized_asset_fails(self):
        wasm = self.root / "dist" / "web" / "pkg" / "simp_app_bg.wasm"
        with wasm.open("r+b") as handle:
            handle.truncate(25 * 1024 * 1024 + 1)
        result = self.run_check()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("asset exceeds 25 MiB", result.stderr)


if __name__ == "__main__":
    unittest.main()
