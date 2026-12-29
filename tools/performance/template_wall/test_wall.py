import re
import tempfile
import tomllib
import unittest
from pathlib import Path

import fixture
import run
import stage
import validate


class WallTests(unittest.TestCase):
    def test_staged_cpu_host_uses_one_renderer_and_maps_optional_gpu(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            seed = root / "seed"
            fixture.generate(seed, 1)
            for skia in (False, True):
                ruvis = root / f"renderer-{skia}"
                ruvis.mkdir()
                features = '[features]\ndesktop = []\n' + ('gpu = []\n' if skia else '')
                (ruvis / "Cargo.toml").write_text(features)
                host = root / f"host-{skia}"
                stage.host(host, seed, ruvis, skia=skia)
                manifest = tomllib.loads((host / "Cargo.toml").read_text(encoding="utf8"))
                self.assertEqual(manifest["dependencies"]["ruvis"]["path"], ruvis.resolve().as_posix())
                self.assertNotIn("ruvue", manifest["dependencies"])
                self.assertIn("dynamic-view", manifest["features"]["default"])
                self.assertNotIn("gpu", manifest["features"]["default"])
                self.assertEqual(manifest["features"]["gpu"], ["ruvis/gpu"] if skia else [])
                self.assertEqual(manifest["package"]["metadata"]["ruvue"]["renderer"]["backend"], "software")

    def test_literal_work_and_control(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            inputs = {}
            for mode in ("wall", "short", "shared"):
                meta = fixture.generate(folder, 2, mode=mode)
                inputs[mode] = meta
                src = (folder / "src/App.rv").read_text(encoding="utf8")
                self.assertNotIn("v-for", src)
                self.assertEqual(src.count("{{ ") + src.count(":class="), meta["bindings"])
                self.assertEqual(len(re.findall(r"<(?:div|window|button|text)\b", src)),
                                 meta["nodes"])
                classes = set(" ".join(re.findall(r' class="([^"]+)"', src)).split())
                selectors = re.findall(r"^\.(\w+) \{", src, re.MULTILINE)
                self.assertFalse(set(selectors) - classes)
                self.assertEqual(len(selectors) + 4, meta["rules"])
                if mode == "wall":
                    self.assertEqual(meta["rules"], 80 * 7 + 12)
                else:
                    self.assertLessEqual(meta["rules"], 93)
            self.assertEqual(inputs["wall"]["template_sha256"], inputs["short"]["template_sha256"])
            self.assertEqual(inputs["short"]["css_sha256"], inputs["shared"]["css_sha256"])

    def test_unpainted_or_overpainted_cell(self):
        stride = fixture.COLS * fixture.TILE_W * 3
        size = (fixture.HEAD + fixture.TILE_H) * stride
        base = bytes(size)
        one = bytearray(size)
        one[fixture.HEAD * stride] = 1
        full = bytearray(one)
        full[fixture.HEAD * stride + fixture.TILE_W * 3] = 1
        frames = dict(mount=base, one=bytes(one), batch=bytes(full), tone=b"\x02" * size)
        validate.check_tiles(frames, 2)
        for stale in [dict(one=base), dict(one=bytes(full)), dict(batch=bytes(one)),
                      dict(tone=bytes(full))]:
            with self.assertRaises(ValueError):
                validate.check_tiles({**frames, **stale}, 2)

    def test_missing_bars(self):
        size = (fixture.HEAD + fixture.TILE_H) * fixture.COLS * fixture.TILE_W
        with self.assertRaisesRegex(ValueError, "bar height"):
            validate.check_styles({"mount": bytes.fromhex("192B48") * size}, 1)

    def test_missing_and_stale_frames(self):
        with self.assertRaises(ValueError):
            validate.parse("", 2)
        record = dict(action="one", index=2, phase="down", digest="updated")
        states = {"one": "updated", "mount": "initial"}
        validate.compare([record], states)
        with self.assertRaises(ValueError):
            validate.compare([dict(record, phase="up")], states)

    def test_profile_counts(self):
        records = [{"syncs": 2, "fallback": value} for value in ("scope=2", "scope=2", "-")]
        self.assertEqual(run.summarize(records)["fallback"], {"scope=2": 2, "-": 1})

    def test_nearest_rank(self):
        stats = run.summarize([{"total": i} for i in range(1, 21)])
        self.assertEqual(stats["total"], dict(median=10.5, p95=19, max=20))


if __name__ == "__main__":
    unittest.main()
