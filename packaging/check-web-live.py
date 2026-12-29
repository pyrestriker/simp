#!/usr/bin/env python3
"""Check a published Preview against the local web build and headers."""

import argparse
import hashlib
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_URL = "https://simp-browser-demo-qc2cik-preview.freebuff.site"
CLOUDFLARE_BEACON = re.compile(
    rb'<script\b[^>]*\bsrc="https://static\.cloudflareinsights\.com/beacon\.min\.js/[^"]*"[^>]*>\s*</script>\n?',
    re.IGNORECASE,
)


def without_platform_injection(html):
    """Drop the analytics script that Cloudflare adds to live HTML."""
    return CLOUDFLARE_BEACON.sub(b"", html)


def expected_headers():
    headers = {}
    in_all = False
    for raw in (ROOT / "web" / "_headers").read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("/"):
            in_all = line == "/*"
        elif in_all and ":" in line:
            name, value = line.split(":", 1)
            headers[name.strip().lower()] = value.strip()
    if not headers:
        raise RuntimeError("web/_headers has no headers for /*")
    return headers


def fetch(url):
    request = urllib.request.Request(
        url,
        headers={"Cache-Control": "no-cache", "User-Agent": "simp-check-web-live/1"},
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            headers = {key.lower(): value for key, value in response.headers.items()}
            return headers, response.read()
    except urllib.error.HTTPError as error:
        raise RuntimeError(f"{url} returned HTTP {error.code}") from error
    except urllib.error.URLError as error:
        raise RuntimeError(f"{url} failed: {error.reason}") from error


def content_type(headers):
    return headers.get("content-type", "").split(";", 1)[0].strip().lower()


def check_headers(label, headers, expected, errors):
    for name, value in expected.items():
        actual = headers.get(name, "")
        if actual.strip().lower() != value.strip().lower():
            errors.append(
                f"{label} header {name} is {actual!r}, expected {value!r}"
            )


def main():
    parser = argparse.ArgumentParser(
        description="Check a published web build against dist/web and web/_headers."
    )
    parser.add_argument("--url", default=DEFAULT_URL, help="site URL (default: Preview)")
    parser.add_argument(
        "--dist", default=str(ROOT / "dist" / "web"), help="local build directory"
    )
    args = parser.parse_args()
    base = args.url.rstrip("/")
    dist = Path(args.dist)
    errors = []
    other_files = []
    try:
        expected = expected_headers()
        local_files = {
            path.relative_to(dist).as_posix(): path.read_bytes()
            for path in dist.rglob("*")
            if path.is_file() and path.relative_to(dist).as_posix() != "_headers"
        }
        for required in ("index.html", "pkg/simp_app_bg.wasm"):
            if required not in local_files:
                raise RuntimeError(f"{dist} must contain {required}")
        local_html = local_files["index.html"]
        local_wasm = local_files["pkg/simp_app_bg.wasm"]
        local_hash = hashlib.sha256(local_wasm).hexdigest()
        other_files = [
            rel
            for rel in sorted(local_files)
            if rel not in ("index.html", "pkg/simp_app_bg.wasm")
        ]

        for rel in sorted(local_files):
            url = base + ("/" if rel == "index.html" else "/" + rel)
            try:
                headers, body = fetch(url)
            except RuntimeError as error:
                errors.append(str(error))
                continue
            if rel == "index.html":
                if without_platform_injection(body) != local_html:
                    errors.append("published HTML does not match local index.html")
                if content_type(headers) != "text/html":
                    errors.append(
                        f"HTML content-type is {headers.get('content-type', '')!r}"
                    )
                check_headers("HTML", headers, expected, errors)
            elif rel == "pkg/simp_app_bg.wasm":
                mime = content_type(headers)
                if mime != "application/wasm":
                    errors.append(
                        f"WASM content-type is {mime!r}, expected application/wasm"
                    )
                if len(body) != len(local_wasm):
                    errors.append(
                        f"WASM size is {len(body)} bytes, expected {len(local_wasm)}"
                    )
                length = headers.get("content-length")
                if length is not None and length != str(len(local_wasm)):
                    errors.append(
                        f"WASM content-length is {length}, expected {len(local_wasm)}"
                    )
                remote_hash = hashlib.sha256(body).hexdigest()
                if remote_hash != local_hash:
                    errors.append(
                        f"WASM SHA-256 is {remote_hash}, expected {local_hash}"
                    )
                check_headers("WASM", headers, expected, errors)
            else:
                if body != local_files[rel]:
                    errors.append(f"published {rel} does not match local {rel}")
                check_headers(rel, headers, expected, errors)
    except (OSError, RuntimeError) as error:
        errors.append(str(error))

    if errors:
        for error in errors:
            print(f"error: {error}", file=sys.stderr)
        return 1
    names = ", ".join(sorted(expected))
    print(f"ok: {base}/ HTML matches local index.html and has deployment headers ({names})")
    print(
        f"ok: {base}/pkg/simp_app_bg.wasm is application/wasm, "
        f"{len(local_wasm)} bytes, SHA-256 {local_hash}, with deployment headers"
    )
    print(
        f"ok: {len(other_files)} other served files match dist/web with deployment "
        f"headers ({', '.join(other_files)})"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
