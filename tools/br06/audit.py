import json
import shutil
import subprocess as sp
from collections import Counter

from bench import LAB, ROOT, write

repos = {n: ROOT.parent / (n + "-br06") for n in ("Ruvis", "Ruvue", "Rufluent")}
repos["Ruvue"] = ROOT


def git(p, *args):
    return sp.check_output(["git", "-C", p, *args]).decode().strip()


def audit():
    out = {}
    for name, path in repos.items():
        rev = git(path, "rev-parse", "HEAD")
        if name == "Rufluent":
            copy = LAB / "audit-rufluent"
            if not copy.exists():
                shutil.copytree(
                    path,
                    copy,
                    ignore=shutil.ignore_patterns("target", ".git", "node_modules"),
                )
                p = copy / "Cargo.toml"
                write(p, p.read_text().replace("../Ruvue/", ROOT.as_posix() + "/"))
            path = copy
        for package in {
            "Ruvis": ["ruvis"],
            "Ruvue": ["ruvue", "ruvue-runtime", "ruvue-cli", "ruvue-compiler"],
            "Rufluent": ["rufluent"],
        }[name]:
            record = {"revision": rev}
            out[package] = record
            for edges in ["normal", "normal,build"]:
                cmd = [
                    "cargo",
                    "tree",
                    "--offline",
                    "--locked",
                    "--target",
                    "x86_64-pc-windows-msvc",
                    "--prefix",
                    "none",
                    "--edges",
                    edges,
                    "-p",
                    package,
                ]
                if name == "Ruvis":
                    cmd += ["--features", "desktop"]
                p = sp.run(cmd, check=False, cwd=path, capture_output=True)
                if p.returncode:
                    raise RuntimeError(p.stderr.decode(errors="replace")[:900])
                items = sorted(
                    {
                        tuple(l.split()[:2])
                        for l in p.stdout.decode().splitlines()
                        if l.strip()
                    }
                )
                record[edges] = items
                print(
                    package,
                    edges,
                    len(items),
                    [n for n, c in Counter(v[0] for v in items).items() if c > 1][:6],
                )
    write(LAB / "audit.json", json.dumps(out, indent=1))


if __name__ == "__main__":
    audit()
