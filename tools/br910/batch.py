from config import here, root, sp, sys

for p in sys.argv[1:]:
    print(p, flush=True)
    with (root / (p + "-series.log")).open("xb") as stream:
        sp.run(
            [sys.executable, "-u", here / "run.py", p],
            stdout=stream,
            stderr=sp.STDOUT,
            check=True,
        )
