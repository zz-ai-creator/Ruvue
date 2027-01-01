"""Offline contract tests for selection, cache validity and reporting."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import verify as v
import verify_ci as ci


class Planner(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.meta = json.loads(v.output("cargo", "metadata", "--no-deps", "--format-version", "1", "--locked"))

    def plan(self, level, packages=(), **opts):
        args = dict(level=level, package=packages, base=None, case=None, reuse=False, native=False, web_parity=False)
        return v.plan(argparse.Namespace(**{**args, **opts}), self.meta)

    def test_css_case_does_not_narrow_full_validation(self):
        level, focused = self.plan("L1", ["ruvue-css"], css_case=["relations/paths", "grid_named"])
        self.assertEqual(level, "L1")
        self.assertEqual(dict(focused)["css-batch"][-4:], ["--case","relations/paths","--case","grid_named"])
        self.assertIn("cli-build", dict(focused))
        self.assertNotIn("desktop", dict(focused))
        with patch.object(v, "changed", return_value=["Cargo.lock"]):
            level, steps = self.plan("L2", css_case=["grid_named"])
            commands = dict(steps)
            self.assertEqual(level, "L3")
            self.assertNotIn("css-batch", commands)
            self.assertIn("desktop", commands)
            self.assertIn("css-batch-contract", commands)

    def test_cross_crate(self):
        names = v.affected(self.meta, {"crates/ruvue-css/src/lib.rs"}, [], True)
        self.assertIn("ruvue-backend-ruvis", names)
        self.assertIn("ruvue-cli", names)
        self.assertNotIn("ruvue-runtime", names)

    def test_shared_and_unknown(self):
        for paths in [[], ["Cargo.lock"], ["apps/cli/Cargo.toml"], ["tools/verify.py"],
                      ["crates/ruvue-view/src/web.rs"]]:
            with patch.object(v, "changed", return_value=paths):
                with self.assertRaises(ValueError):
                    self.plan("L1", case="boxes")
                level, steps = self.plan("L2", case="boxes")
                self.assertEqual(level, "L3")
                self.assertNotIn("--case", dict(steps)["parity"])
                self.assertIn("desktop", dict(steps))

    def test_selection_from_git(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(v, "ROOT", Path(tmp)):
            def git(*args):
                return subprocess.check_output(["git", *args], cwd=tmp)
            git("init", "-q")
            (v.ROOT / "deleted").write_text("first")
            git("add", ".")
            git("-c", "user.name=test", "-c", "user.email=test@example.invalid",
                "-c", "commit.gpgsign=false", "commit", "-qm", "baseline")
            git("mv", "deleted", "staged")
            (v.ROOT / "staged").write_text("second")
            (v.ROOT / "new file").write_text("new")
            self.assertEqual(v.changed(None), {"deleted", "staged", "new file"})

    def test_pr_browser_scope(self):
        steps = dict(self.plan("Core", browser_only=True)[1])
        self.assertNotIn("hosts", steps)
        self.assertTrue({"stability", "inline", "parity", "cli-build"} <= steps.keys())
        self.assertIn("hosts", dict(self.plan("L3")[1]))

    def test_native_coverage(self):
        core = dict(self.plan("Core", native=True, web_parity=True)[1])
        self.assertIn("--all-features", core["features"])
        self.assertIn("--all-features", core["lint"])
        self.assertIn("--workspace", core["workspace"])
        self.assertIn("--ignored", core["hosts"])
        self.assertEqual(core["hosts"].count("--test"), 3)
        self.assertIn("native_examples", core["hosts"])
        self.assertTrue({"stability", "inline", "parity", "cli-build"} <= core.keys())
        self.assertNotIn("--include-ignored", core["hosts"])

    def test_external_and_native(self):
        for name in ("ruvue-web", "ruvue-runtime"):
            level, stages = self.plan("L2", [name])
            self.assertEqual(level, "L2")
            self.assertIn(name, str(stages))

        for flag in ("native", "web_parity"):
            hosts = dict(self.plan("L1", ["ruvue-parser"], **{flag: True})[1])["hosts"]
            self.assertIn("--include-ignored", hosts)
        self.assertIn("image-loader", dict(self.plan("L3")[1]))

    def test_revision_guard(self):
        for results in (["new"], ["pinned", " M tracked"], ["pinned", "?? new"]):
            with patch.object(v, "output", side_effect=results), self.assertRaises(RuntimeError):
                v.verify_revision(v.ROOT, "pinned")
        with patch.object(v, "output", side_effect=["pinned", ""]):
            v.verify_revision(v.ROOT, "pinned")

    def test_levels(self):
        self.assertEqual(list(dict(self.plan("L0")[1])), ["format", "check"])
        self.assertEqual(list(dict(self.plan("L1", ["ruvue-web"])[1])), ["modules"])
        m = dict(self.plan("L2", ["ruvue-css"])[1])
        self.assertIn("module-lint", m)
        self.assertIn("backend-json", m)
        self.assertIn("parity", m)
        l3 = dict(self.plan("L3")[1])
        self.assertIn("workspace", l3)

        self.assertIn("warm-view", l3)
        self.assertNotIn("--test", l3["hosts"])
        self.assertTrue(l3.keys() <= dict(self.plan("L4")[1]).keys())

    def test_ci_graph(self):
        matrix = ci.matrix(self.meta)["include"]
        flat = [n for job in matrix for n in job["packages"]]
        self.assertCountEqual(flat, [p["name"] for p in self.meta["packages"]])
        self.assertEqual(ci.matrix(self.meta, ["Cargo.toml"])["include"], matrix)
        self.assertEqual(ci.matrix(self.meta, ["crates/ruvue-css/src/lib.rs"])["include"][0]["module"], "syntax")

    def test_pass_key(self):
        cmd = ["cargo", "test", "--locked", "-p", "ruvue-web"]
        with tempfile.TemporaryDirectory() as tmp, patch.object(v, "ROOT", Path(tmp)), \
                patch.object(v, "output", side_effect=lambda *a: "input" if a[0] == "git" else "v1"), \
                patch.object(v.os, "environ", {"PATH": os.environ["PATH"]}), \
                patch.object(v.Path, "home", return_value=Path(tmp)):
            f = v.ROOT / "input"
            f.write_bytes(b"a")
            key = v.key_for(cmd)
            self.assertTrue(key)
            self.assertEqual(key, v.key_for(cmd))
            f.write_bytes(b"b")
            self.assertNotEqual(key, v.key_for(cmd))
            f.write_bytes(b"a")
            config = v.ROOT / ".cargo/config.toml"
            config.parent.mkdir()
            config.write_text("[profile.dev]\ndebug = 0")
            daily = v.key_for(cmd)
            self.assertTrue(daily)
            self.assertNotEqual(key, daily)
            config.write_text("[profile.dev]\ndebug = 2")
            self.assertNotEqual(daily, v.key_for(cmd))
            config.write_text("[build]\nrustflags = []")
            self.assertIsNone(v.key_for(cmd))
            config.unlink()
            os.environ["RUSTFLAGS"] = "changed"
            self.assertNotEqual(key, v.key_for(cmd))
            self.assertIsNone(v.key_for(cmd[:-1] + ["ruvue-cli"]))
            os.environ["CI"] = "true"
            self.assertIsNone(v.key_for(cmd))


if __name__ == "__main__":
    unittest.main()
