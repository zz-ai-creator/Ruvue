"""Local paired execution. Run from a Ruvue worktree with RuCache's host.py run."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
# Only tools that consume a generated host or run a local probe opt in.
# Cold, release, isolated Cargo tracers and historical builds retain their own roots.
TOOLS = {
    "br910/ra11.py": "keyed", "br910/ra18.py": "keyed",
    "br910/ra9.py": "watch", "br910/ra9_watch.py": "watch",
    "br910/ra9_pair.py": "watch", "br910/watch.py": "watch",
    "check-watch-transaction.py": "watch",
    "performance/runtime_profile.py": "runtime",
    "performance/runtime_breakdown.py": "runtime",
    "performance/native_dispatch.py": "dispatch",
    "performance/template_wall/run.py": "template",
    "performance/desktop_matrix.py": "desktop",
    "performance/watch_present.py": "watch",
    "performance/collection_profile.py": "collection",
    "performance/local_layout.py": "layout",
    "check-rust-no-vm.py": "no-vm", "check-rust-migration.py": "migration",
    "accept-ruvis.py": "desktop-accept", "host-size.py": "size",
    "events/joint.py": "events", "m36/verify.py": "m36",
    "css-seal.py": "css", "web-seal.py": "web", "wpt/performance.py": "wpt",
}
# These still run under a slot lock, but deliberately use the original environment.
PRIVATE = {
    "bench-pool.py", "bench-startup.py", "motion/release.py",
    "verify.py", "check-ui.py", "check-rust-view.py", "host-benchmark.py",
    "native_baseline.py", "motion/cold.py", "br06/bench.py", "br78/lab.py",
    "br910/run.py", "br910/daily.py", "registry_smoke.py", "rehearse.py",
    "rust-repair-trial.py", "typography-packages.py", "css-compat/editor_split.py",
}


def policy(script):
    name = script.relative_to(ROOT/"tools").as_posix()
    if name == "br910/ra18_report.py":
        return "keyed"
    if name in PRIVATE:
        return None
    if name in TOOLS:
        return TOOLS[name]
    if name.startswith("css-compat/") and name.endswith(".py"):
        return "css"
    if name.endswith(".py"):
        if name.startswith(("events/", "motion/", "performance/", "wpt/", "ap-probe/")):
            return name.partition("/")[0]
        if "/" not in name and name.startswith(("check-", "host-", "web-", "watch-")):
            return "native"
        if name in {"application_cases.py", "component-matrix.py", "visual_matrix.py",
                    "window_lifecycle.py", "offline_batch.py", "offline-shell.py",
                    "css-parity.py", "html-parity.py", "cascade-parity.py", "raster-parity.py",
                    "tag-parity.py", "typography-parity.py", "build-timeline-matrix.py"}:
            return "native"
    raise ValueError(f"unclassified acceptance tool: {name}")


def environment(parent, group, family, slot):
    env = dict(parent)
    if family is None:
        return env
    cache = group/"cache"
    target = cache/"ruvis/cargo"
    env.update(RU_CACHE_ACTIVE="1", RUVUE_CACHE_DIR=str(cache),
               RU_ACCEPT_TARGET=str(target), RU_ACCEPT_SLOT=slot)
    if family in {"template", "events", "m36", "wpt"}:
        env["CARGO_TARGET_DIR"] = str(target)
    if family == "keyed":
        cache.mkdir(exist_ok=True)
        env["RU_METER_STAGE"] = str(cache/("stage-keyed-"+slot))
    if family == "desktop":
        # Audit expects an empty host directory. Only share dependency outputs.
        env["CARGO_BUILD_BUILD_DIR"] = str(group/"desktop-build")
    return env


def snapshot(path):
    """Bind the slot-owned output tree to its receipt, including empty directories."""
    import stat
    digest = hashlib.sha256()
    for base, dirs, files in os.walk(path, onerror=raise_error):
        dirs.sort()
        for name in sorted(dirs + files):
            item = Path(base)/name
            info = item.lstat()
            if (name == ".git" or stat.S_ISLNK(info.st_mode) or
                    getattr(info, "st_file_attributes", 0) & 1024):
                raise ValueError(f"unsafe slot entry {item}")
            digest.update(os.fsencode(item.relative_to(path)) + b"\0")
            if stat.S_ISREG(info.st_mode):
                with item.open("rb") as stream:
                    digest.update(hashlib.file_digest(stream, "sha256").digest())
            elif not stat.S_ISDIR(info.st_mode):
                raise ValueError(item)
    return digest.hexdigest()


def raise_error(error):
    raise error


def prepare_output(quota, root):
    """Only replace a previous, unmodified disposable output in this group."""
    import shutil
    output = quota.safe(root/"output")
    stamp = quota.safe(root/".digest")
    if output.exists():
        if not stamp.is_file() or stamp.read_text() != snapshot(output):
            raise ValueError(f"unowned or modified output {output}")
        stamp.unlink()
        shutil.rmtree(output)
    return output, stamp


def output_position(name, args):
    """Only tools that require a new directory can replace slot contents."""
    if args.count("@out") != 1:
        return False
    i = args.index("@out")
    if name in {"tools/performance/template_wall/run.py", "tools/host-size.py",
                "tools/performance/desktop_matrix.py"}:
        return i > 0 and args[i-1] == "--out" and args.count("--out") == 1
    if name == "tools/performance/runtime_breakdown.py":
        return i == 2 and args[0] == "capture"
    if name == "tools/br910/ra11.py":
        return (i == 1 and len(args) == 2) or (i == 2 and len(args) == 3 and
                                                args[0] in ("--large", "--verify"))
    return i == 1 and name in {
        "tools/br910/ra18.py", "tools/check-rust-migration.py", "tools/check-rust-no-vm.py",
        "tools/performance/runtime_profile.py", "tools/check-watch-transaction.py",
        "tools/performance/native_dispatch.py",
    }


def verified_output(quota, dest):
    root = quota.safe(dest/"output")
    digest = quota.safe(dest/".digest").read_text()
    receipt = json.loads(quota.safe(dest/".complete").read_text())
    if (not root.is_dir() or receipt.get("digest") != digest or
            receipt.get("output") != str(root) or snapshot(root) != digest):
        raise ValueError("missing or modified slot evidence")
    return root


def main(quota, slot, script, *args):
    if slot not in ("A", "B") or Path.cwd().resolve() != ROOT:
        raise ValueError("run at repository root with A or B")
    script = Path(script).resolve(strict=True)
    args = list(args)
    family = policy(script)
    name = script.relative_to(ROOT).as_posix()
    if any(os.getenv(k) for k in ("CI", "GITHUB_ACTIONS", "RU_CACHE_ACTIVE",
            "RUVUE_ISOLATE_PROBES", "RU_METER_STAGE", "RU_ACCEPT_TARGET",
            "CARGO_BUILD_BUILD_DIR", "CARGO_TARGET_DIR", "RUVUE_CACHE_DIR")) or os.getenv("RU_CACHE")=="off":
        raise ValueError("use the original command for explicit isolation, CI or nested runs")
    if any(a.split("=")[0] in {"--cache", "--target-dir"} for a in args):
        raise ValueError("explicit cache/target requires the original command")
    if name == "tools/performance/runtime_breakdown.py" and args[:1] != ["capture"] and args != ["@input"]:
        raise ValueError("managed analysis requires @input")
    if name == "tools/br910/ra18_report.py" and args[1:2] != ["@input"]:
        raise ValueError("managed replay requires @input")
    owner = family or script.stem
    shared = quota.safe(ROOT/"target"/"bc-tools")
    suite = "ra18" if name == "tools/br910/ra18_report.py" else script.stem
    base = quota.safe(shared/(owner+"-"+suite))
    dest = quota.safe(base/slot)
    tool = hashlib.sha256(subprocess.check_output(["rustc","-vV"])).hexdigest()[:20]
    key = hashlib.sha256(os.fsencode(f"accept-v1|{ROOT}|{owner}")).hexdigest()[:24]
    group = quota.ROOT/"Ruvue"/tool/key
    # Serialize both slots. Several tools also own a fixed working directory.
    with quota.acquire(shared), quota.acquire(dest), quota.tracked(group,quota.acquire(group)):
        env = environment(os.environ, group, family, slot)
        complete = quota.safe(dest/".complete")
        pending = quota.safe(dest/".pending")
        output = None
        if "@out" in args:
            if "@input" in args or family is None or not output_position(name, args):
                raise ValueError("expected one disposable output in a managed lane")
            output, stamp = prepare_output(quota, dest)
            args = [str(output) if a == "@out" else a for a in args]
            print(f"managed output: {output}", file=sys.stderr)
        if "@input" in args:
            if name == "tools/performance/runtime_breakdown.py" and args == ["@input"]:
                output = verified_output(quota, dest)
                stamp = quota.safe(dest/".digest")
                args = [str(output)]
            elif name == "tools/br910/ra18_report.py" and len(args) in (3, 4) and args[1] == "@input":
                root = verified_output(quota, dest)
                args[1] = str(root)
                return subprocess.call([sys.executable,"-B",script,*args], env=env)
            else:
                raise ValueError("unexpected slot input")
        complete.unlink(missing_ok=True)
        started = time.monotonic()
        status = subprocess.call([sys.executable,"-B",script,*args], env=env)
        record = dict(tool=name, slot=slot, group=key if family else None,
                      seconds=time.monotonic()-started, status=status,
                      revision=subprocess.check_output(["git","rev-parse","HEAD"],text=True).strip())
        if output is not None and output.is_dir():
            quota.safe(output)
            record.update(output=str(output), digest=snapshot(output))
            stamp.write_text(record["digest"])
        elif output is not None and status == 0:
            raise ValueError("missing requested slot output")
        pending.write_text(json.dumps(record,indent=2),encoding="utf8")
        pending.replace(complete if status == 0 else quota.safe(dest/".failed"))
        return status
