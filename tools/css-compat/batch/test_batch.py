"""Guard coverage, isolation, replay integrity and CSS pixel oracles without running Cargo."""
import io
import json
import os
import runpy
import subprocess
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from PIL import Image
import run
from benchmark import evidence
from offline_batch import batch
from paint_triplet import FRAMES, Triplet
from verify import inventory, manifest, ROOT


class BatchTests(unittest.TestCase):
    def test_reference_integrity(self):
        from reference import BASE, Observations, unique
        import shutil
        cases, _ = run.plan([])
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            json.loads('{"x":1,"x":2}', object_pairs_hook=unique)
        with TemporaryDirectory() as tmp:
            root = Path(tmp) / "copy"
            shutil.copytree(BASE, root)
            log = Observations(root, None, False)
            manifest = log.inspect(cases)
            self.assertEqual((len(cases), manifest["frames"]), (168, 277))
            with self.assertRaisesRegex(ValueError, "case inventory"):
                log.inspect(dict(list(cases.items())[1:]))
            with patch("reference.environment", return_value={"fonts": {}}):
                with self.assertRaisesRegex(ValueError, "font"):
                    log.load(cases)
            with patch("reference.fingerprint", return_value="changed"):
                with self.assertRaisesRegex(ValueError, "Stale"):
                    log.inspect(cases)
            frame = next((root/"frames").glob("*.png"))
            frame.write_bytes(b"corrupted")
            with self.assertRaises(ValueError):
                log.inspect(cases)
            frame.unlink()
            with self.assertRaises(FileNotFoundError):
                log.inspect(cases)

    def test_automatic_profile_checks_fonts_and_ci(self):
        import reference
        env = json.loads((reference.BASE/"manifest.json").read_bytes())["environment"]
        with patch.dict(os.environ, {"WINDIR":"windows"}, clear=True), \
                patch.object(sys, "platform", "win32"), patch.object(Path, "is_file", return_value=True), \
                patch.object(reference, "environment", return_value=env):
            self.assertTrue(reference.prefer_baseline())
            with patch.object(reference, "environment", return_value=dict(env, fonts={})):
                self.assertFalse(reference.prefer_baseline())
            os.environ["CI"] = "true"
            self.assertFalse(reference.prefer_baseline())

    def test_reference_call_contract(self):
        from reference import BrowserObject, Observations
        from types import SimpleNamespace
        with TemporaryDirectory() as tmp:
            work = Path(tmp)
            log = Observations(work,work,True)
            page = BrowserObject(log,0,SimpleNamespace(evaluate=lambda expr: {"x":1,"y":2}))
            page.evaluate("rect")
            log.cursor = 0
            log.recording = False
            self.assertEqual(BrowserObject(log,0,None).evaluate("rect"), {"x":1,"y":2})
            log.cursor = 0
            with self.assertRaisesRegex(ValueError, "input changed"):
                page.evaluate("other")

    def test_seed_loads_seal_with_css_inventory_already_imported(self):
        # pool.snapshot loads fixtures in this process, where verify is the CSS suite.
        from ruvis_snapshot import renderer_revision
        seal = runpy.run_path(str(run.HERE.parent / "css-seal.py"))
        self.assertIs(seal["renderer_revision"], renderer_revision)
        self.assertTrue(callable(seal["fixtures"]))

    def test_pack_requires_the_same_icu_for_each_host_and_producer(self):
        from pool import check_pack, digest
        with TemporaryDirectory() as temp:
            root = Path(temp)
            keys = ["1" * 32, "2" * 32]
            icu = digest(b"icu")
            for key in keys:
                (root / (key + ".exe")).write_bytes(b"exe")
                (root / (key + ".json")).write_text(json.dumps({"icudtl.dat": icu}))
            data = root / "icudtl.dat"
            data.write_bytes(b"icu")
            files = {p.name: digest(p.read_bytes()) for p in root.iterdir()}
            self.assertEqual(check_pack(root, keys, files, None), icu)
            self.assertEqual(check_pack(root, keys, files, icu), icu)
            with self.assertRaisesRegex(ValueError, "mixed ICU"):
                check_pack(root, keys, files, digest(b"other profile"))
            with self.assertRaisesRegex(ValueError, "Incomplete pack"):
                check_pack(root, keys, {k: v for k, v in files.items() if k != data.name}, None)
            (root / (keys[1] + ".json")).write_text("{}")
            with self.assertRaisesRegex(ValueError, "Host index"):
                check_pack(root, keys, files, None)
            data.write_bytes(b"corrupt")
            with self.assertRaisesRegex(ValueError, "Changed"):
                check_pack(root, keys, files, None)

    def test_compile_partitions(self):
        from pool import assignments
        cases, _ = run.plan([])
        inputs = [dict(id=name) for name in cases]
        jobs = assignments(inputs, cases)
        generated = [item["id"] for group in jobs.values() for _, target, chunk in group
                     if target for item in chunk]
        self.assertCountEqual(generated, list(cases))
        self.assertEqual(jobs["preview"][0], ("native", None, inputs))
        self.assertTrue(all(0 < len(chunk) <= 8 for group in jobs.values()
                            for _, target, chunk in group if target))
        self.assertTrue(all(jobs.values()))

    def test_logical_trace_and_frame_inventory(self):
        source = dict(behavior="rust", results=[dict(action="assertBounds", ok=True)],
                      scenario="steps", files={}, theme=None, pixels={"a.png": "ref"})
        actual = dict(source)
        data = dict(inputs={"x": source}, generated=dict(inputs={"x": actual}))
        self.assertEqual(run.compare_paths(data)["identicalAcrossPaths"], 1)
        actual["pixels"] = {"a.png": "other"}
        self.assertEqual(run.compare_paths(data)["identicalAcrossPaths"], 0)
        actual["results"] = []
        with self.assertRaises(RuntimeError):
            run.compare_paths(data)
        actual.update(results=source["results"], pixels={})
        with self.assertRaises(RuntimeError):
            run.compare_paths(data)

    def test_negative_evidence(self):
        with TemporaryDirectory() as folder:
            work = Path(folder)
            (work / "resolution").mkdir()
            (work / "resolution/App.rv").write_bytes(b"app")
            diagnostic = dict(code=1, action="setViewport", message="Invalid viewport width")
            modes = dict(required=diagnostic, off=diagnostic.copy())
            proof = dict(resolution=dict(modes=modes, source=run.digest(b"app")))
            run.validate_negatives(proof, ["resolution"], work)
            modes["off"]["code"] = 0
            with self.assertRaises(RuntimeError):
                run.validate_negatives(proof, ["resolution"], work)
            del modes["off"]
            with self.assertRaises(RuntimeError):
                run.validate_negatives(proof, ["resolution"], work)

    def test_benchmark_entry(self):
        subprocess.run([sys.executable, Path(__file__).with_name("benchmark.py"), "--help"],
                       check=True, stdout=subprocess.PIPE)

    def test_inventory_and_scopes(self):
        cases, isolated = run.plan([])
        self.assertEqual(len(manifest()), 122)
        self.assertEqual(len(isolated), 10)
        self.assertEqual(len(cases), 168)
        rust = [c for c in cases.values() if c["behavior"] == "rust"]
        self.assertEqual((len(rust), sum(c["steps"] for c in rust)), (151, 1726))
        self.assertEqual(sum(c["steps"] for c in cases.values()), 1889)
        self.assertEqual(sum(c["behavior"] == "static" for c in cases.values()), 17)
        self.assertEqual(len(inventory(None, None, ROOT, False)), 113)
        self.assertEqual(len(run.plan(["relations"])[0]), 32)
        self.assertEqual(list(run.plan(["grid_lines", "relations/focus"])[0]),
                         ["grid_lines", "relations/focus"])
        with self.assertRaisesRegex(RuntimeError, "Duplicate"):
            run.plan(["relations", "relations/checked"])
        for invalid in ("gallery", "relations/missing"):
            with self.assertRaises(ValueError):
                run.plan([invalid])
        for bad in ('{"grid":1,"grid":2}', '{}'):
            with patch.object(Path, "read_bytes", return_value=bad.encode()), self.assertRaises(ValueError):
                inventory(None, None, ROOT)

    def test_frame_evidence_follows_scenario_not_output_directory(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            case = folder / "paint"
            case.mkdir()
            path = case / "frame.png"
            steps = [{"screenshot": str(path)}]
            (case / "steps.json").write_text(json.dumps(steps))
            (case / "other.png").write_bytes(b"previous")
            path.write_bytes(b"raw")
            info = {"files": {}}
            report = {"inputs": {"paint": info}}
            paints = {"paint": lambda mode: path.replace(case / (mode + ".png"))}
            run.check_output("paint", folder, paints, report, "required")
            self.assertEqual(info["pixels"], {"frame.png": run.digest(b"raw")})
            with self.assertRaises(FileNotFoundError):
                run.check_output("paint", folder, paints, report, "off")

    def test_steps_and_oracle(self):
        expected = [{"key":"Tab"}, {"assertVisible":"Example"}]
        good = [{"ok": True, "action": next(iter(s))} for s in expected]
        run.verify_actions({"steps":good}, expected)
        for bad in (good[::-1], good[1:], good+good, [dict(good[0], ok=False), good[1]]):
            with self.assertRaises(RuntimeError):
                run.verify_actions({"steps":bad}, expected)
        for stale in (dict(status="failed"), dict(status="passed", inputs={})):
            with self.assertRaises(ValueError):
                evidence(stale)

    def test_protocol_rejects_wrong_generation_and_truncation(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "fake.py"
            path.write_text("""import os,sys,json
sys.stdin.readline()
print(json.dumps(dict(pid=os.getpid(),generation=2,closed=True,engine='native')))
""")
            frame = dict(view=dict(engine="native"))
            real = subprocess.Popen
            with patch("offline_batch.sp.Popen", side_effect=lambda argv, **kw: real([sys.executable, path], **kw)):
                for n in range(2):
                    with self.assertRaises(RuntimeError):
                        batch(path, [frame], [(None, b"")], [0], io.BytesIO(), "negative")
                    path.write_text("import sys\nsys.stdin.readline()\n")

    def test_no_reference_or_state_sharing_between_contexts(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            pages = []
            from contextlib import contextmanager
            @contextmanager
            def page(*args):
                from unittest.mock import Mock
                p = Mock()
                p.screenshot.return_value = b"new"
                pages.append(p)
                yield p
            with patch("paint_triplet.page_for", page):
                cache = {}
                original = Triplet("", "a", "css")
                original.prepare(None, folder, False, cache)
                original.prepare(None, folder, True, cache)
                Triplet("", "a", "different").prepare(None, folder, False, cache)
                original.prepare(None, folder, True, {})
                self.assertEqual(len(pages), 3)
                self.assertTrue(all(p.screenshot.call_count == 3 for p in pages))

    def test_pixel_and_full_frame_boundaries(self):
        fixture = Triplet("", "", "")
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            image = Image.new("RGB", (320, 140))
            for name in FRAMES:
                image.save(folder / f"chrome-{name}.png")
                image.save(folder / f"{name}.png")
            fixture.verify(folder, "required")
            for point in ((0, 0), (199, 95), (208, 0), (303, 95)):
                other = image.copy()
                other.putpixel(point, (0, 0, 1))
                other.save(folder / "base.png")
                with self.assertRaises(AssertionError):
                    fixture.verify(folder, "batch")
            other = image.copy()
            other.putpixel((96, 0), (0, 0, 1))
            other.save(folder / "base.png")
            fixture.verify(folder, "batch")
            with self.assertRaises(AssertionError):
                fixture.verify(folder, "off")


def check_cli(cli):
    with TemporaryDirectory(dir=ROOT / "target") as tmp:
        folder = Path(tmp)
        source = (ROOT / "tools/events/Activation.rv").read_text(encoding="utf8")
        def request(i, text):
            out = folder / str(i)
            out.mkdir()
            path = out / "App.rv"
            path.write_text(text, encoding="utf8")
            return dict(id=str(i), files=[str(path)], scenario=str(out / "steps.json"))
        cases = [request(1, source),
                 request(2, source.replace("240px", "280px")),
                 request(3, source.replace("Log {}", "Changed {}"))]
        slot = folder / "slot"
        def submit(inputs):
            return subprocess.run([cli, "--json"], capture_output=True, timeout=900,
                input=json.dumps(dict(slot=str(slot), cases=inputs)).encode(),
                env=dict(os.environ, RUVUE_DEV_HOST="required", RUVUE_PREPARE_OFFLINE="native"))
        result = submit(cases)
        if result.returncode:
            raise RuntimeError((result.stdout[:600], result.stderr[-600:]))
        data = json.loads(result.stdout)
        a, b, c = [data["cases"][str(i)]["frame"] for i in range(1, 4)]
        assert len(data["hosts"]) == 2 and a["host"] == b["host"] != c["host"]
        assert a["view"] != b["view"] and a["view"]["bridge"]["catalog"] == c["view"]["bridge"]["catalog"]
        assert not slot.exists()
        assert submit(cases[:1] * 2).returncode != 0
        assert submit([request(4, "<template>")]).returncode != 0
        assert not slot.exists()
        slot.mkdir()
        sentinel = slot / "App.rv"
        sentinel.write_text("occupied", encoding="utf8")
        assert submit(cases).returncode != 0 and sentinel.read_text() == "occupied"


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--cli":
        check_cli(sys.argv[2])
        del sys.argv[1:]
    unittest.main()
