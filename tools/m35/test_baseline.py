import json
import unittest

from baseline import distribution, read_runs, VERSIONS


class BaselineTests(unittest.TestCase):
    def setUp(self):
        self.runs = [dict(ver=v, n=i, large="full", start=1, cpu=0,
                          m=[1, 1, 1], end=[1, 1, 1], pages=[1]*12, back=[2]*10)
                     for v in VERSIONS for i in range(4)]

    def load(self):
        return read_runs("\n".join(map(json.dumps, self.runs)), "short")

    def test_interpolation(self):
        self.assertEqual(distribution([0, 10])["p95"], 9.5)
        self.assertEqual(len(self.load()), 8)

    def test_duplicates(self):
        self.runs.append(self.runs[0])
        with self.assertRaises(ValueError):
            self.load()

    def test_missing(self):
        self.runs.pop()
        with self.assertRaises(ValueError):
            self.load()

    def test_incomplete(self):
        self.runs[0]["back"].pop()
        with self.assertRaises(ValueError):
            self.load()

    def test_invalid(self):
        for bad in (float("nan"), float("inf"), -1, True):
            self.runs[0]["start"] = bad
            with self.assertRaises(ValueError):
                self.load()
