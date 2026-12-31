"""Check evidence integrity and workload isolation without generating frames."""
import unittest
from performance import metrics, trend


class Gates(unittest.TestCase):
    def test_native_gates(self):
        data = dict(surface=[dict(ms=1, peakBytes=20, addressChanges=0) for _ in range(5)],
                    canvas=[dict(samples=[[1,2,3] for _ in range(9)], peakBytes=10) for _ in range(3)])
        values = metrics(data)
        self.assertEqual(values["batch"]["ms"], 3)
        point = dict(profile=["dev"], metrics=values)
        self.assertIn("+0.0%", trend([point], point))
        self.assertNotIn("+0.0%", trend([point], dict(point, profile=["release"])))
        for row, key, bad in [(data["surface"][0],"addressChanges",1),
                              (data["canvas"][0],"peakBytes",0),
                              (data["canvas"][1],"samples",[])]:
            old = row[key]
            row[key] = bad
            with self.assertRaises(RuntimeError):
                metrics(data)
            row[key] = old


if __name__ == "__main__":
    unittest.main()
