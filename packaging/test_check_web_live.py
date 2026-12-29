#!/usr/bin/env python3
"""Focused tests for the published-preview checker."""

import hashlib
import http.server
import subprocess
import sys
import tempfile
import threading
import unittest
from pathlib import Path

CHECK = Path(__file__).resolve().with_name("check-web-live.py")
WASM = b"\x00asm\x01\x00\x00\x00"


def serve(
    web,
    beacon=False,
    wasm_mime="application/wasm",
    headers=None,
):
    extra_headers = headers or {
        "Cache-Control": "no-cache",
        "X-Content-Type-Options": "nosniff",
        "Referrer-Policy": "no-referrer",
    }

    class Handler(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *args, **kwargs):
            super().__init__(*args, directory=str(web), **kwargs)

        def log_message(self, *args):
            pass

        def do_GET(self):
            if beacon and self.path == "/":
                body = (web / "index.html").read_bytes().replace(
                    b"</body>",
                    b'<script type="module" src="https://static.cloudflareinsights.com/'
                    b'beacon.min.js/test"></script>\n</body>',
                )
                self.send_response(200)
                self.send_header("Content-Type", "text/html")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)
                return
            super().do_GET()

        def guess_type(self, path):
            if str(path).endswith(".wasm"):
                return wasm_mime
            return super().guess_type(path)

        def end_headers(self):
            for name, value in extra_headers.items():
                self.send_header(name, value)
            super().end_headers()

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    return server, thread


class WebLiveCheckTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.served = self.root / "served"
        self.local = self.root / "local"
        for folder in (self.served, self.local):
            (folder / "pkg").mkdir(parents=True)
            (folder / "index.html").write_text("<title>SIMP</title>\n", encoding="utf-8")
            (folder / "index.js").write_text("console.log('simp');\n", encoding="utf-8")
            snippets = folder / "pkg" / "snippets" / "simp-app-test"
            snippets.mkdir(parents=True)
            (snippets / "inline0.js").write_text("export {};\n", encoding="utf-8")
            (folder / "pkg" / "simp_app_bg.wasm").write_bytes(WASM)
        # The host does not serve the local header config file.
        (self.local / "_headers").write_text("/*\n  Cache-Control: no-cache\n", encoding="utf-8")
        self.start_server()
        self.addCleanup(self.stop_server)

    def start_server(self, **options):
        self.server, self.thread = serve(self.served, **options)
        host, port = self.server.server_address[:2]
        self.url = f"http://{host}:{port}"

    def stop_server(self):
        self.server.shutdown()
        self.server.server_close()
        self.thread.join(timeout=5)

    def run_check(self):
        return subprocess.run(
            [
                sys.executable,
                str(CHECK),
                "--url",
                self.url,
                "--dist",
                str(self.local),
            ],
            capture_output=True,
            text=True,
        )

    def test_matching_preview_passes(self):
        result = self.run_check()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("ok:", result.stdout)
        self.assertIn("SHA-256 " + hashlib.sha256(WASM).hexdigest(), result.stdout)

    def test_html_and_wasm_changes_fail(self):
        (self.local / "index.html").write_text("<title>Other</title>\n", encoding="utf-8")
        (self.local / "pkg" / "simp_app_bg.wasm").write_bytes(WASM + b"extra")
        result = self.run_check()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("published HTML does not match", result.stderr)
        self.assertIn("WASM size", result.stderr)

    def test_cloudflare_beacon_injection_passes(self):
        self.stop_server()
        self.start_server(beacon=True)
        result = self.run_check()
        self.assertEqual(result.returncode, 0, result.stderr)

    def test_wrong_deployment_header_fails(self):
        self.stop_server()
        self.start_server(
            headers={
                "Cache-Control": "no-cache",
                "X-Content-Type-Options": "wrong",
                "Referrer-Policy": "no-referrer",
            }
        )
        result = self.run_check()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("HTML header x-content-type-options", result.stderr)
        self.assertIn("WASM header x-content-type-options", result.stderr)
        self.assertIn("index.js header x-content-type-options", result.stderr)

    def test_wrong_wasm_mime_type_fails(self):
        self.stop_server()
        self.start_server(wasm_mime="application/octet-stream")
        result = self.run_check()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("WASM content-type is 'application/octet-stream'", result.stderr)

    def test_same_size_wasm_hash_change_fails(self):
        (self.local / "pkg" / "simp_app_bg.wasm").write_bytes(WASM[:-1] + b"\xff")
        result = self.run_check()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("WASM SHA-256", result.stderr)

    def test_other_served_files_must_match(self):
        result = self.run_check()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("2 other served files", result.stdout)
        (self.local / "index.js").write_text("changed\n", encoding="utf-8")
        nested = self.local / "pkg" / "snippets" / "simp-app-test" / "inline0.js"
        nested.write_text("changed\n", encoding="utf-8")
        result = self.run_check()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("published index.js does not match local index.js", result.stderr)
        self.assertIn(
            "published pkg/snippets/simp-app-test/inline0.js does not match local "
            "pkg/snippets/simp-app-test/inline0.js",
            result.stderr,
        )

    def test_missing_served_file_fails(self):
        (self.served / "index.js").unlink()
        result = self.run_check()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("index.js returned HTTP 404", result.stderr)


if __name__ == "__main__":
    unittest.main()
