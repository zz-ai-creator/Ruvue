"""Regression checks for generated host reuse and evidence ownership."""
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase, main, mock
from contextlib import ExitStack

from meter_stage import stage, publish, lock_inputs


class Reuse(TestCase):
    def test_stage(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            work = root/"stage"
            names = ("Cargo.toml", "Cargo.lock", "initial.json", "next.json", "mode", "main.rs")

            def generate(value, _, out):
                out.mkdir()
                for name in names:
                    (out/name).write_text(value if name == "initial.json" else name)
                    os.utime(out/name, (1000, 1000))

            with mock.patch.dict(os.environ, RUVUE_CACHE_DIR=str(root), RU_METER_STAGE=str(work)):
                stage(generate, "one", None, root/"out")
                initial = work/"initial.json"
                os.utime(initial, (5000, 5000))
                stage(generate, "one", None, root/"out")
                self.assertEqual(initial.stat().st_mtime, 5000)
                stage(generate, "two", None, root/"out")
                self.assertGreater(initial.stat().st_mtime, 5000)
                self.assertEqual(initial.read_text(), "two")
                (work/"build.rs").touch()
                with self.assertRaises(ValueError):
                    stage(generate, "three", None, root/"out")

    def test_incomplete(self):
        if os.name != "nt":
            self.skipTest("Windows slot locks")
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root/".lease").touch()
            (root/"meter").mkdir()
            for name in ("meter/test.exe", "meter/icudtl.dat"):
                (root/name).touch()
            with ExitStack() as stack, self.assertRaises(FileNotFoundError):
                lock_inputs(stack, root)
            publish(root)
            with ExitStack() as stack:
                lock_inputs(stack, root)
                with ExitStack() as other, self.assertRaises(PermissionError):
                    lock_inputs(other, root)
            (root/"meter/test.exe").write_bytes(b"wrong")
            with ExitStack() as stack, self.assertRaises(ValueError):
                lock_inputs(stack, root)


if __name__ == "__main__":
    main()
