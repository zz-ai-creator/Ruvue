"""Run with python -m unittest discover -s tools/performance."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from fixture import generate
from measure import PHASES, compare, summarize, summary


class PerformanceTests(unittest.TestCase):
    def test_process_medians_and_pooled_counts(self):
        def row(times):
            data = summary([dict(ms=t, pixels=32, nativeScrollMs=0.25) for t in times])
            data["cpuPercent"] = 20
            return dict(readyMs=40, launchMs=48,
                        idle=dict(private=80, rss=64, cpuPercent=0),
                        finalMemory=dict(peakPrivate=100, peakRss=None),
                        **{p: data for p in PHASES})

        report = summarize([row([1] * 19 + [17]), row([2] * 20), row([3] * 18 + [19] * 2)])
        self.assertEqual(report["edit"]["p95"], 2)
        self.assertEqual(report["edit"]["totalOverBudget"], 3)
        self.assertEqual(report["edit"]["totalSamples"], 60)
        self.assertEqual(report["peakPrivateBytes"], 100)
        self.assertIsNone(report["peakRssBytes"])

    def test_targets_and_regression_review(self):
        metrics = dict(readyMs=10, launchMs=12, idleRssBytes=500,
                       **{p: dict(median=4, p95=5) for p in PHASES})
        change = compare(metrics, dict(metrics, idleRssBytes=535,
                                      batch=dict(median=11, p95=12.1)), True)
        self.assertTrue(change["budgets"]["scroll"]["met"])
        self.assertFalse(change["budgets"]["batch"]["met"])
        self.assertIn("idleRssBytes", change["review"])
        self.assertFalse(compare(metrics, metrics, False)["budgets"])

    def test_size_variants_preserve_the_original(self):
        with TemporaryDirectory() as directory:
            entry = Path(directory) / "App.rv"
            original = Path(__file__).with_name("App.rv").read_bytes()
            entry.write_bytes(original)
            (entry.parent / "Row.rv").touch()
            out = entry.parent / "variant" / "App.rv"
            for count in (1, 10, 100):
                generate(entry, out, 1000, count)
                source = out.read_text(encoding="utf8")
                self.assertIn("(1..=1000)", source)
                self.assertIn(f"else {{ {count} }};", source)
                self.assertIn('label.ends_with("1000")', source)
                self.assertIn('self.rows.iter_mut().take(count)', source)
                self.assertEqual(out.with_name("Row.rv").read_bytes(), entry.with_name("Row.rv").read_bytes())
            self.assertEqual(entry.read_bytes(), original)


if __name__ == "__main__":
    unittest.main()
