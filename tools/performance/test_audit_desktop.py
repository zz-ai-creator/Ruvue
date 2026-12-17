"""Run with python -m unittest discover -s tools/performance."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from audit_desktop import ROOT, cargo_packages, imports, inspection


def graph(folder, gpu):
    def node(name, children=()):
        return dict(id=name, features=["gles"] if name == "host" and gpu else [],
                    deps=[dict(pkg=child, dep_kinds=[dict(kind=kind)]) for child, kind in children])

    nodes = [node("host", [("ruvis", None), ("tool", "build"), ("dev", "dev")]),
             node("tool", [("winit", None)]), node("dev"), node("winit"),
             node("ruvis", [("winit", None)] + ([("ruvis-gles", None)] if gpu else []))]
    if gpu:
        nodes.append(node("ruvis-gles"))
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
        (self.root / "LICENSE-Ruvue.txt").write_bytes((ROOT / "LICENSE").read_bytes())

    def test_transitive_paths_and_build_only_edges(self):
        packages, _ = cargo_packages(graph(self.root, False))
        self.assertEqual({p["name"]: p["buildOnly"] for p in packages},
                         {"ruvis": False, "winit": False, "tool": True})

    def test_missing_or_extra_angle_sidecars(self):
        for name in ["libEGL.dll", "libGLESv2.dll"]:
            report = inspection(self.host, "gles", "native", graph(self.root, True), "windows", None)
            self.assertIn("Missing ANGLE DLL pair beside executable", report["issues"])
            (self.root / name).write_bytes(b"fixture")
        report = inspection(self.host, "gles", "native", graph(self.root, True), "windows", None)
        self.assertFalse(report["issues"])
        report = inspection(self.host, "software", "native", graph(self.root, False), "windows", None)
        self.assertIn("Unexpected ANGLE sidecar in software host", report["issues"])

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
