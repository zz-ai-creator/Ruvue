"""A changing Web reference must fail before any native comparison."""
from pathlib import Path
import runpy
import tempfile
import unittest


class Stability(unittest.TestCase):
    def test_unstable_pixels(self):
        tools = runpy.run_path(str(Path(__file__).with_name("css-parity.py")))
        reference = tools["reference"]
        with tempfile.TemporaryDirectory() as folder, tools["sync_playwright"]() as pw:
            directory = Path(folder)
            reference.__globals__["EVIDENCE"] = directory
            browser = pw.chromium.launch(channel="chrome")
            page = browser.new_page(viewport={"width": 50, "height": 50})
            page.set_content("""<body><script>
                let a=0
                function draw(){
                    document.body.style.background="rgb("+a++%255+",0,0)"
                    requestAnimationFrame(draw)
                }
                draw()
            </script>""")
            path = directory / "control.png"
            with self.assertRaisesRegex(RuntimeError, "Unstable Web reference"):
                reference(page, path)
            browser.close()
            self.assertFalse(path.exists())
            self.assertEqual(len(list((directory / "control").glob("[0-4].png"))), 5)
            self.assertTrue(list((directory / "control").glob("delta-*.png")))
            self.assertFalse(tools["REFERENCES"][path.name]["stable"])


if __name__ == "__main__":
    unittest.main()
