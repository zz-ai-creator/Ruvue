"""Run with python -m unittest discover -s tools/performance."""
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from audit_desktop import ROOT, cargo_packages, imports, inspection
from desktop_matrix import build_environment, generated_binary


def graph(folder, gpu):
    def node(name, children=()):
        features = {"host": ["gpu"], "ruvis": ["gpu"]} if gpu else {}
        return dict(id=name, features=features.get(name, []),
                    deps=[dict(pkg=child, dep_kinds=[dict(kind=kind)]) for child, kind in children])

    nodes = [node("host", [("ruvis", None), ("tool", "build"), ("dev", "dev")]),
             node("tool", [("winit", None)]), node("dev"), node("winit"),
             node("ruvis", [("winit", None)])]
    return dict(resolve=dict(root="host", nodes=nodes),
                packages=[dict(id=n["id"], name=n["id"], version="1.0.0", license="MIT",
                               manifest_path=str(folder / "Cargo.toml")) for n in nodes])


class DistributionAudit(unittest.TestCase):
    def setUp(self):
        workspace = TemporaryDirectory()
        self.addCleanup(workspace.cleanup)
        self.root = Path(workspace.name)
        self.host = self.root / "App.exe"
        self.host.write_bytes(b"fixture")
        (self.root / "main.rs").write_text("fn main() {}")
        (self.root / "LICENSE").write_text("fixture")
        (self.root / "LICENSE-Ruvis.txt").write_text("fixture")
        assets = ROOT / "crates/ruvue-backend-ruvis/assets/chromium"
        (self.root / "LICENSE-Ruvue.txt").write_bytes(
            (ROOT / "apps/cli/LICENSE").read_bytes() + b"\n"
            + (assets / "NOTICE").read_bytes() + (assets / "LICENSE").read_bytes())

    @patch.dict(os.environ, RUVUE_OUTPUT_DIR="export", RUVUE_CACHE_DIR="old-cache")
    def test_matrix_requires_generated_host_and_all_inputs(self):
        env = build_environment(self.root)
        self.assertNotIn("RUVUE_OUTPUT_DIR", env)
        self.assertEqual(os.environ["RUVUE_OUTPUT_DIR"], "export")
        cache = self.root / "cache"
        self.assertEqual(Path(env["RUVUE_CACHE_DIR"]), cache)
        folder = cache / "hosts" / "key"
        folder.mkdir(parents=True)
        host = folder / "app.exe"
        host.write_bytes(b"host")
        result = dict(executable=str(host), hostCache=dict(key="key"))
        for name in ("Cargo.toml", "Cargo.lock", "main.rs"):
            with self.assertRaises(ValueError):
                generated_binary(result, env)
            (folder / name).touch()
        self.assertEqual(generated_binary(result, env), host.resolve())
        with self.assertRaises(ValueError):
            generated_binary(dict(result, executable=str(self.host)), env)
        with self.assertRaises(ValueError):
            generated_binary(dict(result, hostCache=dict(key="other")), env)

    def test_missing_image_notice_is_not_a_complete_license(self):
        (self.root / "LICENSE-Ruvue.txt").write_bytes((ROOT / "apps/cli/LICENSE").read_bytes())
        report = inspection(self.host, "software", "native", graph(self.root, False), "windows", None)
        self.assertEqual(report["issues"], ["Missing or stale LICENSE-Ruvue.txt"])

    def test_transitive_paths_and_build_only_edges(self):
        packages, _ = cargo_packages(graph(self.root, False))
        self.assertEqual({p["name"]: p["buildOnly"] for p in packages},
                         {"ruvis": False, "winit": False, "tool": True})

    def test_host_and_ruvis_must_select_the_same_renderer(self):
        for renderer in ("software", "gpu"):
            metadata = graph(self.root, renderer == "gpu")
            report = inspection(self.host, renderer, "native", metadata, "windows", None)
            self.assertFalse(report["issues"])
            for name, feature in (("host", "gpu"), ("ruvis", "gpu")):
                meta = graph(self.root, renderer == "gpu")
                node = next(n for n in meta["resolve"]["nodes"] if n["id"] == name)
                node["features"] = [] if renderer == "gpu" else [feature]
                bad = inspection(self.host, renderer, "native", meta, "windows", None)
                self.assertIn("Unexpected renderer features", bad["issues"])
        report = inspection(self.host, "gpu", "native", graph(self.root, True), "linux", None)
        self.assertIn("Unexpected renderer features", report["issues"])

    def test_device_dependencies_belong_to_ruvis(self):
        for owner in ("ruvis", "host"):
            meta = graph(self.root, True)
            meta["packages"].append(dict(id="driver", name="ash", version="1", license="MIT"))
            nodes = meta["resolve"]["nodes"]
            nodes.append(dict(id="driver", features=[], deps=[]))
            node = next(n for n in nodes if n["id"] == owner)
            node["deps"].append(dict(pkg="driver", dep_kinds=[dict(kind=None)]))
            report = inspection(self.host, "gpu", "native", meta, "windows", None)
            expected = [] if owner == "ruvis" else ["Direct graphics dependency in host: ash"]
            self.assertEqual(report["issues"], expected)

    def test_empty_executable(self):
        self.host.write_bytes(b"")
        report = inspection(self.host, "software", "native", graph(self.root, False), "windows", None)
        self.assertIn("Empty executable", report["issues"])

    def test_stale_notices_wrong_engine_and_resources(self):
        (self.root / "LICENSE-Ruvue.txt").write_text("obsolete")
        (self.root / "LICENSE-Ruvis.txt").unlink()
        (self.root / "Font.woff2").touch()
        (self.root / "main.rs").write_text('families:vec!["Example".into(),"sans-serif".into()]')
        report = inspection(self.host, "software", "v8", graph(self.root, True), "windows", None)
        self.assertEqual(len(report["issues"]), 4)
        self.assertEqual(report["requestedFontStacks"], [("Example", "sans-serif")])
        self.assertEqual(report["fontFiles"], ["Font.woff2"])
        self.assertNotIn(str(self.root), str(report))

    @patch("audit_desktop.subprocess.check_output",
           return_value="Dump of file example.dll\n  Kernel32.DLL\n  kernel32.dll\n  DWRITE.dll\n")
    def test_imports_are_case_insensitive(self, _run):
        self.assertEqual(imports("dumpbin", self.host), ["dwrite.dll", "kernel32.dll"])
