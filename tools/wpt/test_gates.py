"""Negative controls for the evidence and transfer gates. No host or downloads."""
import hashlib
import json
import unittest
from evidence import assess, HERE
from performance import metrics, trend


class Gates(unittest.TestCase):
    def test_pinned_inputs(self):
        entries = json.loads((HERE/"manifest.json").read_bytes())["files"]
        debt = json.loads((HERE/"differences.json").read_bytes())
        runnable = [e for e in entries if "tests" in e]
        self.assertGreaterEqual(sum(e["tests"] for e in runnable if e["path"] != debt[0]["path"]), 203)
        self.assertEqual(len(debt), 1)
        self.assertEqual(set(debt[0]["expected"]["v8"]),set(debt[0]["expected"]["quickjs"]))
        self.assertEqual(len(debt[0]["expected"]["v8"]), 6)
        self.assertIn(debt[0]["path"], {e["path"] for e in runnable})

    def test_difference_is_exact(self):
        path = "dom/abort/event.any.js"
        item = dict(path=path, mode="events", apis=["AbortSignal.reason"], tests=1,
                    namesSha256=hashlib.sha256(b'["reason"]').hexdigest())
        debt = [dict(path=path, reason="missing exception", owner="script",
                     expected={e:{"reason":"known"} for e in ("v8","quickjs")})]
        for row, ok in [([1,"reason","known"],True),([0,"reason",None],False),
                        ([1,"reason","changed"],False),([2,"reason","known"],False),
                        ([1,"other","known"],False)]:
            report = dict(engine="v8",results={path:dict(status=0, tests=[row])})
            self.assertEqual(not assess(report,[item],{"AbortSignal.reason":{}},debt), ok)
            self.assertEqual(bool(assess(report,[item],{"AbortSignal.reason":{}},[])), row[0] != 0)

    def test_transfer_limits(self):
        def rows(counts):
            return [dict(ms=1,peakBytes=8,samples=[[0]]*8+[[1]+counts]) for _ in range(3)]
        pixels = dict(sha256=dict(cli="cli",v8="a",quickjs="b"),
                      surface=[dict(ms=2,peakBytes=8,addressChanges=0) for _ in range(5)])
        commands = dict(cli="cli")
        for e in ("v8","quickjs"):
            pixels[e]=rows([1,0,6,6])
            commands[e]=dict(host=pixels["sha256"][e],single=rows([0,128,0]),batch=rows([0,1,0]))
        values = metrics(pixels,commands)
        point = dict(profile=["dev"],metrics=values)
        self.assertIn("+0.0%",trend([point],point))
        self.assertNotIn("+0.0%",trend([point],dict(point,profile=["release"])))
        for obj,key in [(pixels["surface"][1],"addressChanges"),(pixels["quickjs"][0]["samples"][-1],-1),
                        (commands["v8"]["batch"][1]["samples"][-1],2)]:
            obj[key]+=1
            with self.assertRaises(RuntimeError):
                metrics(pixels,commands)
            obj[key]-=1


if __name__ == "__main__":
    unittest.main()
