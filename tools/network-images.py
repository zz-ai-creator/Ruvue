"""Run from the workspace after cargo build -p ruvue-cli. Requires OpenSSL."""
import argparse
import json
import os
import ssl
import subprocess
import tempfile
import threading
from collections import Counter
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

hits = Counter()
svg = b'<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10"/></svg>'


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        path = self.path
        hits[path] += 1
        if path == "/missing":
            return self.send_error(404)
        if path in ("/okdowngrade", "/loop", "/forward"):
            self.send_response(302)
            self.send_header("Location", http + "/ok" if path == "/okdowngrade"
                             else "/loop" if path == "/loop" else "/ok")
            self.end_headers()
            return
        body = b"invalid" if path == "/invalid" else svg
        self.send_response(200)
        self.send_header("Content-Length", str(33554433 if path == "/large" else len(body)))
        self.send_header("Content-Type", "text/html" if path == "/html" else "image/svg+xml")
        self.send_header("Cache-Control", "no-store" if path == "/fresh" else "max-age=60")
        self.end_headers()
        self.wfile.write(body)


def certificate(folder):
    def run(*args):
        subprocess.run(["openssl", *args], cwd=folder, check=True, stderr=subprocess.PIPE)

    common = ["req", "-newkey", "rsa:2048", "-nodes"]
    run(*common, "-x509", "-days", "1", "-subj", "/CN=TestCA", "-keyout", "ca.key",
        "-out", "ca.pem", "-addext", "basicConstraints=critical,CA:TRUE")
    run(*common, "-new", "-subj", "/CN=localhost", "-keyout", "key", "-out", "csr")
    (folder / "ext").write_text("subjectAltName=IP:127.0.0.1\nbasicConstraints=CA:FALSE\nextendedKeyUsage=serverAuth\n")
    run("x509", "-req", "-in", "csr", "-CA", "ca.pem", "-CAkey", "ca.key",
        "-CAcreateserial", "-days", "1", "-extfile", "ext", "-out", "cert")
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.load_cert_chain(folder / "cert", folder / "key")
    return ctx


def cli(*args):
    result = subprocess.run([exe, *args, "--json"], stdout=subprocess.PIPE, timeout=300)
    if result.returncode:
        raise RuntimeError(result.stdout[-1600:])
    return json.loads(result.stdout)


def verify(folder):
    subprocess.run(["cargo", "test", "--locked", "-p", "ruvue-runtime", "--features",
                    "network-images", "loopback_tls", "--", "--ignored"], check=True,
                   env=dict(os.environ, IMAGE_TEST_CA=str(folder / "ca.pem"),
                            IMAGE_TEST_URL=f"https://127.0.0.1:{tls.server_port}/ok"))
    assert hits["/ok"] == hits["/okdowngrade"] == 1
    hits.clear()
    entry = folder / "App.rv"
    cases = dict(forward=None, invalid="Invalid image", html="Unsupported image content type",
                 large="Image too large", loop="Too many image redirects")
    images = "".join(f'<img src="{http}/{key}" alt="{key}" width="24px" height="24px" />' for key in cases)
    entry.write_text(f'<template><window width="320px" height="300px">{images}</window></template>')
    disabled = cli("tree", entry)
    assert not hits and all(n["imageError"] == "Network images disabled"
                            for n in disabled["elements"] if n["type"] == "img")
    enabled = cli("tree", entry, "--network-images")
    actual = {n["label"]: n.get("imageError") for n in enabled["elements"] if n["type"] == "img"}
    assert actual == cases, actual
    assert hits["/ok"] == 1
    example = Path("examples/images")
    template = (example / "App.rv").read_text().replace("./mark.svg", http + "/fixed")
    template = template.replace("@assets/missing.png", http + "/missing")
    for engine in ("quickjs", "v8"):
        for path, expected in (("/cached", 1), ("/fresh", 2)):
            hits.clear()
            entry.write_text(template.replace("@assets/card.svg", http + path))
            result = cli("test", entry, "--scenario", (example / "smoke.json").resolve(),
                         "--network-images", "--engine", engine)
            assert result["ok"] and hits[path] == expected and hits["/missing"] == 1, hits
    print("Network image checks passed")


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--cli", type=Path)
exe = parser.parse_args().cli or Path(os.getenv("CARGO_TARGET_DIR", "target")) / "debug" / (
    "ruvue.exe" if os.name == "nt" else "ruvue")
with tempfile.TemporaryDirectory(dir="target") as tmp, \
        ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server, \
        ThreadingHTTPServer(("127.0.0.1", 0), Handler) as tls:
    http = f"http://127.0.0.1:{server.server_port}"
    folder = Path(tmp).resolve()
    tls.socket = certificate(folder).wrap_socket(tls.socket, server_side=True)
    for listener in (server, tls):
        threading.Thread(target=listener.serve_forever, daemon=True).start()
    try:
        verify(folder)
    finally:
        server.shutdown()
        tls.shutdown()
