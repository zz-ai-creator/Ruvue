"""Integration and evidence rejection tests for the GitHub-only gate."""
import hashlib
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from ci_batch import git, prepare
import ci_skia
from ruvis_snapshot import renderer_revision, source_revision, verify_source_set, verify_snapshot, LOCAL
from verify_ci import inspector_host, renderer
from ci_evidence import (check, check_plan, check_sources, frozen_baseline, inventory,
                         paired_pixels, visual_receipts)


class BaselinePreflight(unittest.TestCase):
    def test_frozen_names_and_stages(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "fixture.rs"
            path.write_text("#[test]\nfn current() {}\nfn old() {}", encoding="utf8")
            base = dict(stages=["workspace", "desktop"],
                        tests={"module::current": ["workspace", "desktop", "desktop"]})
            check_sources(base, [path])
            for name, stages in [("old", ["workspace"]), ("current", []), ("current", ["removed"])]:
                with self.subTest(name=name, stages=stages), self.assertRaisesRegex(ValueError, name):
                    check_sources(dict(base, tests={name: stages}), [path])

    def test_reject_duplicate_baseline_key(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "baseline.json"
            path.write_text('{"tests":{"one":[],"one":["desktop"]}}', encoding="utf8")
            with patch("ci_evidence.BASE", path), self.assertRaisesRegex(ValueError, "Duplicate"):
                frozen_baseline()

    def test_batch_coverage(self):
        base = dict(css=["isolated", "group"], groups=["group"], quickjs=["group/item"],
                    cases={"group/item": ["script", 3, "a" * 64]})
        item = dict(behavior="script", steps=3)
        plan = dict(cases={"group/item": item}, isolated=["isolated"])
        check_plan(base, plan)
        for change in [dict(steps=2), dict(behavior="rust")]:
            with self.assertRaisesRegex(ValueError, "group/item"):
                check_plan(base, dict(plan, cases={"group/item": item | change}))
        for change in [dict(isolated=[]), dict(cases={})]:
            with self.assertRaises(ValueError):
                check_plan(base, plan | change)
        with self.assertRaisesRegex(ValueError, "QuickJS"):
            check_plan(dict(base, quickjs=[]), plan)


class RendererSnapshot(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.inventory = self.root / "expected.sha256"
        rows = []
        for name in ("Cargo.toml", "crates/ruvis/src/lib.rs", "vendor/helper/Cargo.toml"):
            file = self.root / name
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(name.encode())
            rows.append(f"{hashlib.sha256(file.read_bytes()).hexdigest()}  {name}\n")
        self.inventory.write_text("".join(rows), encoding="utf8")

    def test_source_set_rejects_extras_modification_and_deletion(self):
        before = verify_source_set(self.root, self.inventory)
        self.assertTrue(before.startswith("sha256:"))
        for name in ("build.rs", "crates/ruvis/build.rs", "vendor/helper/build.rs", ".cargo"):
            extra = self.root / name
            extra.touch()
            with self.subTest(name=name), self.assertRaises(ValueError):
                verify_source_set(self.root, self.inventory)
            extra.unlink()
        source = self.root / "crates/ruvis/src/lib.rs"
        source.write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "modified"):
            verify_source_set(self.root, self.inventory)
        source.unlink()
        with self.assertRaisesRegex(ValueError, "Missing"):
            verify_source_set(self.root, self.inventory)

    def test_duplicate_digest_record_is_invalid(self):
        self.inventory.write_bytes(self.inventory.read_bytes() * 2)
        with self.assertRaisesRegex(ValueError, "Invalid"):
            verify_source_set(self.root, self.inventory)

    def test_renderer_identity_for_both_host_path_forms(self):
        pin = verify_snapshot(LOCAL)
        for path in (LOCAL, LOCAL / "crates/ruvis"):
            with self.subTest(path=path):
                self.assertEqual(source_revision(path), pin)

    def test_only_verified_skia_archive_is_exported(self):
        env = self.root / "job.env"
        archive = self.root / "sdk.tar.gz"
        archive.write_bytes(b"bad")
        with self.assertRaisesRegex(ValueError, "Skia SDK SHA-256"):
            ci_skia.install(archive, env)
        self.assertFalse(env.exists())
        archive.write_bytes(b"reviewed")
        digest = hashlib.sha256(b"reviewed").hexdigest()
        with patch.object(ci_skia, "SHA256", digest):
            ci_skia.install(archive, env)
        self.assertEqual(env.read_text().splitlines(), [
            "SKIA_BINARIES_URL=file://" + archive.resolve().as_posix(),
            "RUVUE_SKIA_SHA256=" + digest,
        ])

    def test_renderer_rejects_unrelated_cargo_source(self):
        pkg = dict(name="ruvis", manifest_path=str(self.root / "crates/ruvis/Cargo.toml"))
        with patch("ruvis_snapshot.subprocess.check_output", return_value=json.dumps(dict(packages=[pkg]))):
            with self.assertRaisesRegex(RuntimeError, "Unexpected Ruvis dependency"):
                renderer_revision(LOCAL)

    @patch.dict(os.environ, GITHUB_ACTIONS="true", RUVUE_PIN="different")
    def test_bundled_snapshot_requires_matching_ci_pin(self):
        with self.assertRaisesRegex(ValueError, "CI Ruvis digest"):
            renderer(LOCAL)
        with (patch.dict(os.environ, RUVUE_PIN=verify_snapshot(LOCAL)),
              patch("verify_ci.output", return_value=" M vendor/ruvis/Cargo.toml")):
            with self.assertRaisesRegex(ValueError, "differs from the checkout"):
                renderer(LOCAL)

    @patch.dict(os.environ, GITHUB_ACTIONS="true")
    def test_local_snapshot_cannot_supply_a_ci_receipt(self):
        with self.assertRaisesRegex(ValueError, "CI requires the bundled"):
            renderer(self.root)


class InspectorEvidence(unittest.TestCase):
    def test_rejects_plain_host_wrong_engine_and_missing_view(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            exe = root / "app.exe"
            exe.touch()
            view = exe.with_suffix(".rvui")
            manifest = root / "Cargo.toml"
            main = root / "main.rs"
            manifest.write_text('[dependencies]\nruvis={features=["inspector-live"]}')
            main.write_text('scene.start_inspector()')
            report = dict(ok=True, executable=str(exe), engine="quickjs")
            with self.assertRaisesRegex(ValueError, "Uninstrumented"):
                inspector_host(report, "quickjs")
            main.write_text('scene.start_inspector(); scene.set_inspector_provider("ruvue",Some(data))')
            inspector_host(report, "quickjs")
            with self.assertRaisesRegex(ValueError, "native"):
                inspector_host(report, "native")
            report.update(engine="native", execution="rust-view", view=str(view))
            with self.assertRaisesRegex(ValueError, "view"):
                inspector_host(report, "native")
            view.write_bytes(b"view")
            inspector_host(report, "native")
            manifest.write_text('[dependencies]\nruvis={features=[]}')
            with self.assertRaisesRegex(ValueError, "Uninstrumented"):
                inspector_host(report, "native")


class Integration(unittest.TestCase):
    def test_reviewed_batch(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            def cmd(*args):
                return git(root, *args)
            cmd("init", "-q", "-b", "main")
            cmd("config", "user.name", "test")
            cmd("config", "user.email", "test@example.invalid")
            cmd("remote", "add", "origin", root.as_posix())
            cmd("commit", "--allow-empty", "-qm", "base")
            base = cmd("rev-parse", "HEAD")
            entries = []
            for i, file in enumerate(["one", "two", "one"], 1):
                cmd("switch", "-q", "--detach", base)
                (root / file).write_text(str(i))
                cmd("add", file)
                cmd("commit", "-qm", file)
                sha = cmd("rev-parse", "HEAD")
                cmd("update-ref", f"refs/pull/{i}/head", sha)
                entries.append(f"{i}@{sha}")
            cmd("switch", "-q", "main")
            head, branch = prepare(root, base, entries[:2], publish=True)
            self.assertEqual(head, cmd("rev-parse", branch))
            self.assertEqual(cmd("ls-tree", "--name-only", head).splitlines(), ["one", "two"])
            for invalid in [[], entries, entries[:1] * 2, [f"1@{base}"], ["--help"]]:
                with self.assertRaises(ValueError):
                    prepare(root, base, invalid, publish=True)
            with self.assertRaises(ValueError):
                prepare(root, head, entries[:2], publish=True)
            self.assertEqual(cmd("rev-parse", "HEAD"), base)
            self.assertEqual(cmd("status", "--porcelain"), "")


class Evidence(unittest.TestCase):
    def setUp(self):
        ids = dict(revision="commit", renderer="pin")
        self.report = dict(**ids, level="L3", requested="L3", revision_verified=True, dirty=False,
                           stages=[dict(name="hosts", tests=["test host ... ok"], status="passed")])
        self.suite = dict(candidate=True, cli_sha256="cli", passed=["css"],
                          batch=dict(cli="debug", groups=["group"]))
        self.desktop = dict(**ids, lifecycle=["web"], probes=[["cli"]], core=False, suite=self.suite, cli_sha256="cli")
        def inputs():
            return {"case": dict(behavior="script", scenario="actions", results=[dict(ok=True)])}
        self.batch = dict(**ids, dirty=False, mode="seal", engine="v8", cli="debug", releaseCli="cli",
                          status="passed", inputs=inputs(), quickjs=dict(inputs=inputs()),
                          generated=dict(inputs=inputs()))
        self.baseline = dict(renderer="pin", lifecycle=["web"], probes=[["cli"]], **inventory(self.report, self.suite, self.batch))

    def validate(self):
        check(self.report, self.desktop, self.batch, self.baseline, "commit", "L3")

    def test_cli_reuse_needs_both_artifact_maps_and_passing_tests(self):
        self.baseline["stages"] = ["workspace", "cli-artifacts", "cli"]
        self.baseline["tests"] = {"host": ["cli", "workspace"]}
        rows = self.report["stages"] = [
            dict(name="workspace", tests=["test host ... ok"], status="passed"),
            dict(name="cli-artifacts", status="passed"),
            dict(name="cli", status="reused", evidence="identical CLI artifacts in workspace")]
        with self.assertRaises(ValueError):
            self.validate()
        for row in rows[:2]:
            row["cli_artifacts"] = {"ruvue.exe": "a" * 64, "tests.exe": "b" * 64}
        self.validate()
        rows[1]["cli_artifacts"]["tests.exe"] = "c" * 64
        with self.assertRaises(ValueError):
            self.validate()

    def test_missing_or_failed(self):
        self.validate()
        for obj, key, value in [
            (self.report, "revision_verified", False), (self.report, "dirty", True),
            (self.report, "revision", "stale"), (self.report, "stages", []),
            (self.report["stages"][0], "tests", ["test host ... ignored"]),
            (self.report["stages"][0], "status", "reused"),
            (self.desktop, "probes", []), (self.desktop, "lifecycle", []),
            (self.batch, "dirty", True), (self.batch["inputs"]["case"], "scenario", "replacement"),
            (self.desktop, "renderer", "other"), (self.suite, "passed", []),
            (self.batch, "engine", "quickjs"), (self.batch, "releaseCli", "other"),
            (self.batch["generated"]["inputs"]["case"], "results", []),
            (self.batch["quickjs"]["inputs"]["case"], "results", [dict(ok=False)]),
        ]:
            with self.subTest(key=key):
                old, obj[key] = obj[key], value
                with self.assertRaises(ValueError):
                    self.validate()
                obj[key] = old


class VisualReceipts(unittest.TestCase):
    def test_chrome_drift(self):
        batch = dict(visualProfile="windows-warp-v1", renderer="pin", chrome="updated")
        baseline = dict(profile="windows-warp-v1", renderer="pin", chromeVersion="pinned")
        with self.assertRaisesRegex(ValueError, "visual environment"):
            visual_receipts(batch, baseline)

    def test_each_engine_is_independent(self):
        def run():
            return {"inputs": {"example": {"behavior": "script", "results": [{"action": "screenshot"}],
                                           "pixels": {"frame.png": "a" * 64}}}}
        batch = dict(**run(), generated=run(), quickjs=run())
        paired_pixels(batch)
        for engine in (batch, batch["generated"], batch["quickjs"]):
            row = engine["inputs"]["example"]
            original = row["pixels"]
            for altered in ({"frame.png": "b" * 64}, {}):
                row["pixels"] = altered
                with self.assertRaises(ValueError):
                    paired_pixels(batch)
            row["pixels"] = original
        for altered in ({}, {"frame.png": "invalid"}):
            for engine in (batch, batch["generated"], batch["quickjs"]):
                engine["inputs"]["example"]["pixels"] = altered
            with self.assertRaisesRegex(ValueError, "screenshot evidence"):
                paired_pixels(batch)


if __name__ == "__main__":
    unittest.main()
