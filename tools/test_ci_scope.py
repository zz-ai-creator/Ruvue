"""Planning invariants. No Cargo, browser or renderer needed."""
import argparse
import json
import unittest
from unittest.mock import patch

import application_cases as cases
import ci_scope as ci
import verify
from verify_ci import build_identity


class ScopeTests(unittest.TestCase):
    def test_application_inventory(self):
        inventory = []
        for name, source, fixture, count, engines in cases.CASES:
            entry = cases.ROOT / source
            self.assertTrue(entry.resolve(strict=True).is_relative_to(cases.ROOT))
            path = entry.with_name(fixture).resolve(strict=True)
            self.assertTrue(path.is_relative_to(cases.ROOT))
            self.assertEqual(len(json.loads(path.read_bytes())), count)
            inventory.extend(f"application:{name}:{engine}" for engine in engines)
        baseline = json.loads((cases.ROOT / "tools/ci-baseline.json").read_bytes())
        self.assertEqual(inventory, [s for s in baseline["lifecycle"] if s.startswith("application:")])
        self.assertEqual(len(inventory), len(set(inventory)))
        self.assertEqual(ci.select(["examples/locale-switch/test.json"])["examples"], ["locale-switch"])

    def test_application_evidence(self):
        good = dict(ok=True, engine="native", requiresVm=False, steps=[dict(ok=True)])
        cases.check_report(good, "native", [{}])
        for change in (dict(ok=False), dict(engine="v8"), dict(requiresVm=True),
                       dict(steps=[]), dict(steps=[dict(ok=False)])):
            with self.assertRaises(ValueError):
                cases.check_report(good | change, "native", [{}])

    def test_build_identity(self):
        args = ("0123456789abcdef", "x86_64-pc-windows-msvc")
        build, name = build_identity("0.2.2", 123, 2, *args)
        self.assertEqual(build, "0.2.2.123")
        self.assertEqual(name, "Ruvue-0.2.2.123-x86_64-pc-windows-msvc-0123456789ab-r2")
        self.assertEqual(build_identity("0.2.2", 123, 1, *args)[0], build)
        with self.assertRaises(ValueError):
            build_identity(build, 1, 1, *args)

    def test_reference_union(self):
        docs = ["README.md", "README.zh-CN.md", "docs/guide/install.md", "docs/media/demo.png"]
        self.assertEqual(ci.select(docs)["jobs"], ["markdown"])
        self.assertEqual(ci.select(docs + ["editors/vscode/src/index.ts"])["jobs"], ["editor", "markdown"])
        for path in ("tools/docs.py", "docs/reference/elements.md", "docs/guide/templates.md"):
            self.assertEqual(ci.select(docs + [path])["jobs"], ["generated"])

    def test_published_assets_are_not_test_inputs(self):
        docs = ["README.md", "README.zh-CN.md", "docs/compatibility/libraries.md",
                "docs/media/css-gallery.json", "docs/media/css-gallery.png",
                "examples/css-gallery/README.md", "tools/css-compat/DIFFERENCES.md",
                "editors/vscode/README.md"]
        for asset in ("docs/media/css-gallery.json", "docs/media/screens/demo.JPEG",
                      "docs/media/chart.csv", "docs/media/demo.webm"):
            self.assertEqual(ci.select([asset])["jobs"], ["markdown"])
        self.assertEqual(ci.select(docs)["jobs"], ["markdown"])
        self.assertEqual(ci.select(docs + ["docs/reference/css-probes.json"])["jobs"], ["generated"])
        self.assertIn("affected", ci.select(docs + ["examples/counter/smoke.json"])["jobs"])
        for path in ("tools/ci-baseline.json", "tools/css-compat/visual-cases.json",
                     "examples/css-gallery/smoke.json", "docs/media/generate.py", "docs/other.json"):
            self.assertIn("desktop", ci.select(docs + [path])["jobs"], path)

    def test_fail_closed(self):
        for path in ("Cargo.lock", "crates/ruvue-css/Cargo.toml", "crates/ruvue-parser/README.md",
                     "apps/cli/src/starter-agents.md", "crates/ruvue-view/src/lib.rs",
                     ".github/workflows/verification.yml", "examples/unknown/App.rv", "other"):
            self.assertIn("desktop", ci.select(["README.md", path])["jobs"], path)
        self.assertEqual(ci.select([])["level"], "L3")
        for event in ("schedule", "workflow_dispatch", "merge_group", "pull_request", "push"):
            self.assertEqual(ci.plan(event, "refs/heads/main", "0"*40, "a"*40)["level"], "L3")
        self.assertEqual(ci.plan("push", "refs/heads/release/x", "", "")["level"], "L3")
        self.assertEqual(ci.plan("push", "refs/tags/v1", "", "")["level"], "L4")

    def test_push_range_and_branch_union(self):
        before, head, base = "a"*40, "b"*40, "c"*40

        def output(*args):
            if args[1] == "rev-parse":
                return head
            if args[1] == "merge-base":
                return base
            self.assertEqual(args[:5], ("git", "diff", "--no-renames", "--name-only", "-z"))
            self.assertEqual(args[-2:], (head, "--"))
            return {before: "README.md\0docs/old.md\0", base: "Cargo.lock\0"}[args[-3]]

        with patch.object(ci, "output", output):
            self.assertEqual(ci.plan("push", "refs/heads/main", before, head)["jobs"], ["markdown"])
            self.assertIn("desktop", ci.plan("push", "refs/heads/dev", before, head)["jobs"])
        with patch.object(ci, "output", side_effect=OSError):
            self.assertIn("desktop", ci.plan("push", "refs/heads/main", before, head)["jobs"])

    def test_dependencies_and_scenarios(self):
        names = ["ruvue-css", "ruvue-compiler", "ruvue-cli"]
        meta = {"packages": [dict(name=name, manifest_path=str(verify.ROOT / "crates" / name / "Cargo.toml"),
                                  dependencies=[{"name": names[i-1]}] if i else [])
                             for i, name in enumerate(names)]}
        files = ["crates/ruvue-css/src/lib.rs", "examples/counter/Counter.rv", "examples/counter/smoke.json"]
        result = ci.select(files, meta)
        self.assertEqual(result["packages"], sorted(names))
        self.assertEqual(result["examples"], ["counter"])
        self.assertIn("affected", result["jobs"])
        result = ci.select(files + ["crates/ruvue-runtime/src/lib.rs"], meta)
        self.assertEqual(result["domains"], ["css", "runtime", "web"])
        self.assertEqual(result["packages"], [])

    def test_full_coverage(self):
        baseline = json.loads((verify.ROOT / "tools/ci-baseline.json").read_bytes())
        for level in ("L3", "L4"):
            args = argparse.Namespace(level=level, case=None, reuse=False, native=False, web_parity=False)
            _, steps = verify.plan(args, {"target_directory": str(verify.ROOT / "target")})
            names = [name for name, _ in steps]
            self.assertTrue(set(baseline["stages"]) <= set(names))
            if level == "L4":
                self.assertTrue({"release", "packaging"} <= set(names))


if __name__ == "__main__":
    unittest.main()
