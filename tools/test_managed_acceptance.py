"""Portable tests for managed acceptance routing and evidence isolation."""
import contextlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import managed_acceptance as managed


class FakeQuota:
    @staticmethod
    def safe(path):
        if path.resolve() != path.absolute():
            raise ValueError(path)
        return path

    @staticmethod
    @contextlib.contextmanager
    def acquire(path):
        path.mkdir(parents=True, exist_ok=True)
        yield

    @staticmethod
    def tracked(_, lock):
        return lock


class Managed(unittest.TestCase):
    def test_policy(self):
        tools = managed.ROOT/"tools"
        for name in managed.TOOLS.keys() | managed.PRIVATE:
            self.assertTrue((tools/name).is_file(), name)
        for name in managed.PRIVATE:
            self.assertIsNone(managed.policy(tools/name))
        for name in ("events/joint.py", "css-compat/native_hosts.py", "check-rust-no-vm.py"):
            self.assertTrue(managed.policy(tools/name))
        with self.assertRaises(ValueError):
            managed.policy(tools/"unknown.py")

    def test_private_and_fresh(self):
        with tempfile.TemporaryDirectory() as temp:
            group = Path(temp)
            self.assertEqual(managed.environment({}, group, None, "A"), {})
            env = managed.environment({}, group, "desktop", "B")
            self.assertIn("CARGO_BUILD_BUILD_DIR", env)
            self.assertNotIn("CARGO_TARGET_DIR", env)
            a, b = [managed.environment({}, group, "keyed", slot) for slot in "AB"]
            self.assertEqual(a["RU_ACCEPT_TARGET"], b["RU_ACCEPT_TARGET"])
            self.assertNotEqual(a["RU_METER_STAGE"], b["RU_METER_STAGE"])

    def test_replacement(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp).resolve()
            out, stamp = managed.prepare_output(FakeQuota, root)
            out.mkdir()
            file = out/"input"
            file.write_text("first")
            with self.assertRaises(ValueError):
                managed.prepare_output(FakeQuota, root)
            digest = managed.snapshot(out)
            stamp.write_text(digest)
            (root/".complete").write_text(json.dumps(dict(digest=digest, output=str(out))))
            self.assertEqual(managed.verified_output(FakeQuota, root), out)
            file.write_text("edited")
            for check in (managed.prepare_output, managed.verified_output):
                with self.assertRaises(ValueError):
                    check(FakeQuota, root)
            self.assertEqual(file.read_text(), "edited")
            file.write_text("first")
            managed.prepare_output(FakeQuota, root)
            self.assertFalse(out.exists())

    def test_read_only_args(self):
        name = "tools/performance/runtime_breakdown.py"
        self.assertFalse(managed.output_position(name, ["@out"]))
        self.assertTrue(managed.output_position(name, ["capture", "cli", "@out", "--reference", "dir"]))
        self.assertFalse(managed.output_position("tools/br910/ra18_report.py", ["log", "@out", "x"]))

    def test_managed_consumer(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(managed.os.environ, {}, clear=True):
            root = Path(tmp).resolve()
            FakeQuota.ROOT = root/"cache"
            for name, args, at in [
                ("performance/runtime_breakdown.py", ["@input"], 0),
                ("br910/ra18_report.py", ["log", "@input", "out"], 1),
            ]:
                script = root/"tools"/name
                script.parent.mkdir(parents=True)
                script.touch()
                with (patch.object(managed, "ROOT", root), patch.object(Path, "cwd", return_value=root),
                      patch.object(managed.subprocess, "check_output", side_effect=lambda *a, **kw: "sha" if kw.get("text") else b"rustc"),
                      patch.object(managed.subprocess, "call", return_value=0) as call,
                      patch.object(managed, "verified_output", return_value=root/"data")):
                    (root/"data").mkdir(exist_ok=True)
                    self.assertEqual(managed.main(FakeQuota, "A", script, *args), 0)
                    self.assertEqual(call.call_args.args[0][3+at], str(root/"data"))
                    args[at] = str(root/"data")
                    with self.assertRaisesRegex(ValueError, "requires @input"):
                        managed.main(FakeQuota, "A", script, *args)

    def test_ci(self):
        with patch.dict(managed.os.environ, {"CI":"true"}, clear=True):
            with self.assertRaisesRegex(ValueError, "isolation"):
                managed.main(FakeQuota, "A", "tools/check-ui.py")


if __name__ == "__main__":
    unittest.main()
