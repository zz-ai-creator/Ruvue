"""Desktop probe contract tests. No window or GPU is required."""
import json
import unittest

from desktop import COUNTS, collect, phase_stats, summarize


def events():
    yield dict(type="ready", debug=False, engine="quickjs", renderer="software", gpu=None,
               width=800, height=600, scale=1, readyMs=9)
    clock = 10
    for name, count in COUNTS.items():
        yield dict(type="phase", phase=name)
        clock += 1000
        for i in range(count):
            clock += 17 if i == 1 else 10
            sample = dict(type="sample", phase=name, pixels=320, ms=20 if name == "batch" else 10,
                          atMs=clock, presentMs=4, submissions=2)
            if name == "blocked":
                sample["workerStalled"] = True
            yield sample
    yield dict(type="done", ok=True, rows=100, edits=101)


def replay(data, *, renderer="software", exited=False):
    marks = iter(range(1, 9))

    def snapshot():
        mark = next(marks)
        if exited and mark == 8:
            return mark, None
        return mark, dict(cpu=mark / 2, privateBytes=400, rssBytes=500,
                          peakPrivateBytes=600, peakRssBytes=800)

    return collect(map(json.dumps, data), snapshot, 0, "quickjs", renderer)


class DesktopTests(unittest.TestCase):
    def test_warm_summary_and_interval_boundaries(self):
        run = replay(events())
        self.assertEqual((run["launchMs"], run["readyMs"]), (1000, 9))
        data = summarize([run] * 5)
        self.assertEqual(data["peakPrivateBytes"], 600)
        self.assertEqual(data["phases"]["idle"]["cpuPercent"], 50)
        self.assertIsNone(data["phases"]["idle"]["latencyMs"])
        self.assertIsNone(data["phases"]["blocked"]["intervalMs"])
        self.assertEqual(data["phases"]["scroll"]["intervalMs"]["n"], 825)
        self.assertEqual(data["phases"]["batch"]["observedSubmissions"], 1000)
        self.assertEqual(data["phases"]["scroll"]["intervalsOver16ms"], 5)
        self.assertEqual(data["phases"]["batch"]["actionsOver16ms"], 500)
        self.assertEqual(data["phases"]["batch"]["damagePixels"]["p50"], 320)
        self.assertTrue(data["budgets"]["batch"]["met"])

    def test_nearest_rank_and_overruns(self):
        samples = [dict(ms=i, atMs=i, pixels=11, presentMs=2) for i in range(1, 21)]
        stats = phase_stats(samples)
        self.assertEqual(stats["latencyMs"]["p95"], 19)
        self.assertEqual(stats["latencyMs"]["p50"], 10.5)
        self.assertEqual(stats["actionsOver16ms"], 4)

    def test_last_resource_sample_unavailable(self):
        summary = summarize([replay(events(), exited=True)])
        self.assertEqual(summary["peakRssBytes"], 800)
        self.assertIsNone(summary["phases"]["recovery"]["cpuPercent"])
        self.assertEqual(summary["phases"]["recovery"]["resourceSamples"], 0)

    def test_reject_fallback_or_software_emulation(self):
        rows = list(events())
        rows[0].update(renderer="gles", gpu="ANGLE (Direct3D11)")
        self.assertEqual(replay(rows, renderer="gles")["ready"]["renderer"], "gles")
        for gpu in ("Microsoft Basic Render Driver Direct3D11", "WARP Direct3D11", None, ""):
            rows[0]["gpu"] = gpu
            with self.assertRaises(ValueError):
                replay(rows, renderer="gles")
        rows[0]["gpu"] = "ANGLE (Direct3D11)"
        rows[3]["gpuFallback"] = "device lost"
        with self.assertRaises(ValueError):
            replay(rows, renderer="gles")

    def test_reject_bad_measurements(self):
        for index, change in [(0, {"debug": True}), (0, {"scale": 2}),
                              (1, {"phase": "edit"}), (3, {"pixels": 0}),
                              (4, {"atMs": 1}), (5, {"ms": -1}),
                              (-4, {"workerStalled": False}), (-1, {"edits": 100})]:
            rows = list(events())
            rows[index].update(change)
            with self.subTest(index=index, change=change), self.assertRaises(ValueError):
                replay(rows)
        rows = list(events())
        for data in (rows[:-1], rows[:3] + rows[4:], rows + rows[-1:]):
            with self.assertRaises(ValueError):
                replay(data)


if __name__ == "__main__":
    unittest.main()
