"""Trust boundaries for Verification receipts, exercised on Actions."""
import datetime as dt
import io
import json
import time
import unittest
import zipfile
import ci_fingerprint as fp


class LiteEvidence(unittest.TestCase):
    def test_pair(self):
        import api_lite_report as lite
        cases = sorted({c for group in lite.default_plan().values() for c in group})
        lines = [f"test {case} ... ok\n".encode() for case in cases]
        log = b"".join(lines)
        data = lite.measured(log)
        lite.verify_pair(json.dumps(data), log)
        for corrupt in (log + lines[0], log[len(lines[0]):], log.replace(b"ok", b"ignored", 1)):
            with self.assertRaises(ValueError):
                lite.measured(corrupt)
        data["members"][next(iter(lite.default_plan()))]["score"] = 0
        with self.assertRaises(ValueError):
            lite.verify_pair(json.dumps(data), log)

    def test_scoring(self):
        import api_lite_report as lite
        key = next(iter(lite.default_plan()))
        plan = {key: ["a", "b"]}
        results = {"a": "pass", "b": "skip"}
        run = dict(digest=lite.report(plan, None)["digest"], commit="0"*40,
                   platform="test", evidence="fixture", results={key: results})
        self.assertIsNone(lite.report(plan, run)["members"][key]["score"])
        results["b"] = "fail"
        self.assertEqual(lite.report(plan, run)["members"][key]["score"], 50)
        with self.assertRaises(ValueError):
            lite.report({key: ["a", "b", "c"]}, run)


class Fingerprints(unittest.TestCase):
    def test_release_cannot_reuse_ordinary_desktop(self):
        self.assertTrue(fp.reuse_desktop("push", "refs/heads/main"))
        self.assertFalse(fp.reuse_desktop("push", "refs/tags/v0.2.3"))
        self.assertFalse(fp.reuse_desktop("schedule", "refs/heads/main"))
        self.assertFalse(fp.reuse_desktop("workflow_dispatch", "refs/heads/main"))
        self.assertFalse(fp.reuse_desktop("push", ""))

    def setUp(self):
        self.now = dt.datetime.now(dt.timezone.utc)
        self.run = dict(id=12, run_attempt=1, head_sha="sha", head_branch="release/0.2",
                        path=fp.WORKFLOW, status="completed", conclusion="success", event="push",
                        head_repository=dict(full_name="owner/project"), created_at=self.now.isoformat())
        self.state = dict(revision="sha", keys=dict(chrome="browser", desktop="sha", shell="compiler"))
        self.files = {"cli.bin": b"cli", "desktop.json": json.dumps({"cli_sha256": fp.digest(b"cli")}).encode()}
        self.meta = dict(run="12", attempt="1", revision="sha", expires=time.time()+1800,
                         keys=dict(self.state["keys"], desktop="other"),
                         files={k: fp.digest(v) for k, v in self.files.items()})

    def validate(self):
        self.files["manifest.json"] = json.dumps(self.meta).encode()
        return fp.validate(self.files, self.state, self.run)

    def test_trust(self):
        self.assertTrue(fp.trusted(self.run, "owner/project", self.now))
        for change in (dict(event="pull_request"), dict(head_branch="dev"), dict(path="other"),
                       dict(conclusion="cancelled"), dict(status="queued"), dict(conclusion="failure"),
                       dict(head_repository=dict(full_name="fork/project")),
                       dict(created_at=(self.now-dt.timedelta(days=4)).isoformat())):
            self.assertFalse(fp.trusted(dict(self.run, **change), "owner/project", self.now))

    def test_invalidation(self):
        self.assertEqual(self.validate(), {"chrome", "shell"})
        self.state["keys"]["shell"] = "changed"
        self.assertEqual(self.validate(), {"chrome"})
        self.state["keys"]["chrome"] = "new fonts"
        self.assertEqual(self.validate(), set())
        self.meta["keys"]["desktop"] = "sha"
        with self.assertRaises(ValueError):
            self.validate()

    def test_mismatches(self):
        for name, value in dict(run="13", attempt="2", revision="wrong", expires=0).items():
            original = self.meta[name]
            self.meta[name] = value
            with self.assertRaises(ValueError):
                self.validate()
            self.meta[name] = original
        self.files["cli.bin"] = b"tampered"
        with self.assertRaises(ValueError):
            self.validate()

    def test_reject_unbound_host_files(self):
        name = "1" * 32 + ".exe"
        for files in ({}, {name: b"modified"}, {"../escape.exe": b"cli"}):
            with self.assertRaises(ValueError):
                fp.restore_pool(files, {name: fp.digest(b"cli")})
        with self.assertRaises(ValueError):
            fp.restore_pool({"../x": b"cli"}, {"../x": fp.digest(b"cli")})

    def test_harness_digests(self):
        import ci_host_tests as ht
        from ci_desktop import HOSTS
        names = ht.targets(HOSTS, "views")
        proof = dict(hashes={k: k for k in names + ["application"]})
        row = dict(testCommands=[[str(ht.PACK / (k + ".exe")), "--ignored", "--test-threads=1"]
                                 for k in names], binaryHashes=proof["hashes"].copy())
        ht.validate(HOSTS, "views", proof, row)
        for name in proof["hashes"]:
            with self.assertRaises(ValueError):
                ht.validate(HOSTS, "views", proof, dict(row, binaryHashes={**proof["hashes"], name: "wrong"}))
        with self.assertRaises(ValueError):
            ht.validate(HOSTS, "views", proof, dict(hostBuild="cargo", command=["cargo", "test"]))
        ht.validate(HOSTS, "views", proof, dict(hostBuild="cargo", command=["cargo", "test"], compiled=1))

    def test_desktop_partition(self):
        import argparse
        import copy
        import ci_desktop as ci
        import verify
        for level in ("L3", "L4"):
            args = argparse.Namespace(level=level, case=None, reuse=False, native=False, web_parity=False)
            _, steps = verify.plan(args, {"target_directory": str(fp.OUT)})
            if level == "L4":
                command = dict(steps)["release"]
                self.assertEqual(command[command.index("--target-dir") + 1], str(fp.OUT / "l4-tests"))
            expected = dict(level=level, revision="test", renderer="pin")
            reports = {part: dict(**expected, shard=part, revision_verified=True, dirty=False,
                       stages=[dict(name=n, command=c, status="passed", seconds=1, tests=[])
                               for n, c in ci.selected(steps, part, level)]) for part in ci.SHARDS}
            stages = [n for n, _ in steps]
            self.assertEqual([r["name"] for r in ci.combine(reports, expected, stages)], stages)
            for mutate in (*(lambda r, name=name: r.pop(name) for name in ci.SHARDS),
                           lambda r: r["views"]["stages"][0].update(command=r["hosts"]["stages"][0]["command"]),
                           lambda r: r["css"].update(revision="other"),
                           lambda r: r["web"]["stages"].pop(),
                           lambda r: r["batch"]["stages"].extend(r["batch"]["stages"]),
                           lambda r: r["rust"]["stages"][0].update(status="failed")):
                invalid = copy.deepcopy(reports)
                mutate(invalid)
                with self.assertRaises(ValueError):
                    ci.combine(invalid, expected, stages)

    def test_archive(self):
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, "w") as z:
            z.writestr("test", b"abc")
        data = buf.getvalue()
        self.assertEqual(fp.unpack(data, "sha256:" + fp.digest(data)), {"test": b"abc"})
        with self.assertRaises(ValueError):
            fp.unpack(data, "wrong")


if __name__ == "__main__":
    unittest.main()
