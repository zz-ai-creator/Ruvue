"""Ruvue verification planner. Always run from the repository containing this file."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess as sp
import sys
import time

from ruvis_snapshot import LOCAL, verify_snapshot

ROOT = Path(__file__).resolve().parents[1]
PY = [sys.executable, "-X", "utf8"]
PURE = {"ruvue-css", "ruvue-web", "ruvue-parser", "ruvue-view"}
VISUAL = {"ruvue-css", "ruvue-compiler", "ruvue-backend-ruvis"}


def registry_revision():
    raise RuntimeError("The development Ruvis snapshot has no published registry equivalent")


def renderer_revision(directory):
    import tomllib
    directory = directory.resolve(strict=True)
    if directory.name == "ruvis" and directory.parent.name == "crates":
        directory = directory.parents[1]
    digest = verify_snapshot(directory)
    if directory != LOCAL.resolve(strict=True):
        verify_snapshot(LOCAL)
    packages = tomllib.loads((ROOT / "Cargo.lock").read_text())["package"]
    metadata = json.loads(output("cargo", "metadata", "--format-version", "1", "--locked"))
    for graph in (packages, metadata["packages"]):
        actual = [p for p in graph if p["name"] == "ruvis" or p["name"].startswith("ruvis-")]
        if sum(p["name"] == "ruvis" for p in actual) != 1 or any(p.get("source") for p in actual):
            raise RuntimeError("Expected a single bundled Ruvis source")
        for pkg in actual:
            if "manifest_path" in pkg and not Path(pkg["manifest_path"]).resolve().is_relative_to(LOCAL.resolve()):
                raise RuntimeError(f"Unexpected Ruvis dependency {pkg['manifest_path']}")
    return digest


def output(*args):
    return sp.check_output(args, cwd=ROOT, text=True, encoding="utf8").rstrip("\r\n")


def changed(base):
    """Include staged, unstaged, deleted, both sides of moves and new files."""
    ref = output("git", "merge-base", "HEAD", base) if base else "HEAD"
    return set(filter(None, (output("git", "diff", "--no-renames", "--name-only", "-z", ref) +
                             output("git", "ls-files", "--others", "--exclude-standard", "-z")).split("\0")))


def affected(metadata, files, explicit, transitive):
    members = {p["name"]: p for p in metadata["packages"]}
    names = set(explicit)
    if not names <= members.keys():
        raise ValueError("Unknown workspace package")
    for path in files:
        owner = next((name for name, p in members.items() if
                      (ROOT / path).is_relative_to(Path(p["manifest_path"]).parent)), None)
        if not owner or path.endswith(("Cargo.toml", "Cargo.lock", "build.rs")):
            return None
        names.add(owner)
    if not names or (not explicit and names & {"ruvue-view", "ruvue-runtime", "ruvue-build"}):
        return None
    if transitive:
        while True:
            more = {name for name, pkg in members.items()
                    if any(d["name"] in names for d in pkg["dependencies"])}
            if more <= names:
                break
            names.update(more)
        # The V8 adapter is a separate Cargo project outside the workspace.
        if names & {"ruvue-runtime", "ruvue-quickjs"}:
            return None
    return sorted(names)


def plan(args, metadata):
    level = args.level
    domains = set(getattr(args, "ci_domain", []))
    selected = []
    css_cases = getattr(args, "css_case", None)
    if level in ("L1", "L2"):
        try:
            files = set() if args.package else changed(args.base)
        except sp.CalledProcessError:
            files = set()
        selected = affected(metadata, files, args.package, level == "L2")
        if not selected:
            if level == "L1":
                raise ValueError("No safe local scope. Specify --package or --css-case. Submit to CI for full coverage.")
            level = "L3"
    steps = []
    def add(name, *cmd):
        steps.append((name, list(map(str, cmd))))
    def cargo(name, command, *opts):
        add(name, "cargo", command, "--locked", *opts)

    if level == "L0":
        add("format", "cargo", "fmt", "--all", "--check")
        cargo("check", "check", "--workspace")
        return level, steps
    full = level in ("L3", "L4")
    if not selected:
        add("format", "cargo", "fmt", "--all", "--check")
        cargo("workspace-tree", "tree", "--workspace", "--all-features", "--prefix", "none")
        cargo("runtime-tree", "tree", "-p", "ruvue-runtime", "--all-features", "--edges", "normal", "--prefix", "none")
        cargo("features", "test", "-p", "ruvue-compiler", "-p", "ruvue-backend-ruvis", "--all-features")
        cargo("lint", "clippy", "--workspace", "--all-targets", "--all-features", "--", "-D", "warnings")
        if full:
            cargo("default-lint", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings")
        cargo("workspace", "test", "--workspace")
        cargo("cli-artifacts", "test", "-p", "ruvue-cli", "--no-run")
        cargo("cli", "test", "-p", "ruvue-cli")
    else:
        packages = [item for name in selected for item in ("-p", name)]
        cargo("modules", "test", *packages)
        if domains and "ruvue-compiler" in selected:
            cargo("features", "test", "-p", "ruvue-compiler", "-p", "ruvue-backend-ruvis", "--all-features")
        elif "ruvue-backend-ruvis" in selected:
            cargo("backend-json", "test", "-p", "ruvue-backend-ruvis", "--all-features")
        if level == "L2":
            cargo("module-lint", "clippy", *packages, "--all-targets", "--all-features", "--", "-D", "warnings")
    if full or domains & {"web", "runtime", "template"}:
        cargo("hosts", "test", "-p", "ruvue-cli", "--", "--ignored", "--test-threads=1")
    elif args.native or args.web_parity:
        bins = ["ruvis", "ruvis_visual"] + (["native_examples"] if args.native else [])
        cargo("hosts", "test", "-p", "ruvue-cli", *[i for b in bins for i in ("--test", b)],
              "--", "--include-ignored" if selected and "ruvue-cli" not in selected else "--ignored",
              "--test-threads=1")
    visual = (full or bool(domains) or args.web_parity or args.case or getattr(args, "browser_only", False)
              or (level == "L2" and VISUAL.intersection(selected)))
    if visual or css_cases:
        cli = Path(metadata["target_directory"]) / "debug" / ("ruvue.exe" if os.name == "nt" else "ruvue")
        if getattr(args, "ci_shard", None) not in (None, "build"):
            cli = ROOT / "target/shared/debug/ruvue.exe"
        cargo("cli-build", "build", "-p", "ruvue-cli")
    if visual:
        add("stability", *PY, "tools/test_css_parity.py")
        if full or not args.case or args.case == "inline":
            add("inline", *PY, "tools/css-parity.py", "--cli", cli, "--inline-widths")
        if full or args.case != "inline":
            opts = ["--case", args.case] if args.case and not full else []
            if args.reuse and selected:
                opts += ["--reuse-references"]
            add("parity", *PY, "tools/css-parity.py", "--cli", cli, *opts)
    if full or css_cases or "css" in domains:
        default_browser = Path(os.getenv("ProgramFiles", "C:/Program Files")) / "Google/Chrome/Application/chrome.exe"
        browser = os.getenv("RUVUE_BROWSER", default_browser)
    if full or "web" in domains:
        cargo("v8", "test", "--manifest-path", "crates/ruvue-v8/Cargo.toml",
              "--target-dir", metadata["target_directory"])
        if full or "runtime" in domains:
            add("network-images", *PY, "tools/network-images.py", "--cli", cli)
        cargo("runtime-probes", "test", "--release", "-p", "ruvue-runtime", "--lib",
              "--test", "standard_events", "--test", "native_transactions", "--", "--ignored", "--test-threads=1")
        for suffix, args_ in (("default", []), ("full", ["--drag", "--effects", "--empty",
                                                       "--source-modifiers", "--selection", "--clipboard"])):
            add("joint-" + suffix, *PY, "tools/events/joint.py", "pinned" if os.getenv("RUVUE_VERIFY_REGISTRY") == "1" else os.getenv("RUVIS_PATH", "pinned"), *args_)
        flags = ["--tsc-js", os.environ["RUVUE_TSC_JS"]] if os.getenv("RUVUE_TSC_JS") else []
        if full:
            add("desktop", *PY, "tools/css-seal.py", "--browser", browser, *flags)
        else:
            add("web-hosts", *PY, "tools/web-seal.py", "--cli", cli, *flags)
    if full or domains & {"runtime", "template"}:
        add("warm-view", *PY, "tools/check-rust-view.py", cli, "--cargo")
        if level == "L4":
            import tempfile
            add("packaging", *PY, "tools/rehearse.py", Path(tempfile.gettempdir()) / f"ruvue-{time.time_ns()}")
            # Integration tests can relink ruvue.exe. Keep the attested CLI untouched.
            cargo("release", "test", "--workspace", "--release",
                  "--target-dir", str(ROOT / "target/l4-tests"))
    if full or css_cases or "css" in domains:
        script = "tools/css-compat/batch/run.py"
        selection = [] if full or "css" in domains or css_cases == ["all"] else [x for case in css_cases for x in ("--case", case)]
        add("css-batch-contract", *PY, "tools/css-compat/batch/test_batch.py", *(["--cli", cli] if full or "css" in domains else []))
        if not full and "css" in domains:
            cargo("release-cli", "build", "-p", "ruvue-cli", "--release")
            add("css-batch", *PY, script, cli, "--browser", browser, "--seal",
                cli.parent.parent / "release" / cli.name)
        elif not full:
            add("css-batch", *PY, script, cli, "--browser", browser, *selection)
    return level, steps


def key_for(cmd):
    """Only used for local, explicitly requested pure leaf suites."""
    if os.getenv("CI") or len(cmd) < 5 or not all(name in PURE for name in cmd[4::2]):
        return None
    import platform
    import shutil
    h = hashlib.sha256()
    def record(item):
        h.update(json.dumps(item, sort_keys=True).encode() + b"\0")
    record([cmd, str(ROOT), platform.platform(), platform.machine(), dict(os.environ),
            output("rustc", "-vV"), output("cargo", "-Vv"), shutil.which("cargo"), sys.version])
    if os.getenv("CARGO_HOME") or os.getenv("RUSTC_WRAPPER") or os.getenv("RUSTC_WORKSPACE_WRAPPER"):
        return None
    for parent in [ROOT, *ROOT.parents, Path.home()]:
        if any((parent / ".cargo" / file).exists() for file in ("config", "config.toml")):
            return None
    for file in sorted(output("git", "ls-files", "-z", "--cached", "--others",
                              "--exclude-standard").split("\0")):
        if not file:
            continue
        path = ROOT / file
        if path.is_symlink() or not path.is_file():
            return None
        record([file, hashlib.sha256(path.read_bytes()).hexdigest()])
    return h.hexdigest()


def prepare_v8(metadata, standalone=False):
    """Same unprivileged Windows junction used by tools/ruvis-hello.ps1."""
    if os.name != "nt":
        return
    build = Path(metadata["target_directory"]) / "debug/build"
    link = build / "gn_root"
    if link.exists():
        return
    host = re.search(r"^host: (.+)$", output("rustc", "-vV"), re.M)[1]
    manifest = ["--manifest-path", "crates/ruvue-v8/Cargo.toml"] if standalone else []
    graph = json.loads(output("cargo", "metadata", *manifest, "--locked", "--all-features",
                              "--filter-platform", host, "--format-version", "1"))
    crate = next((Path(p["manifest_path"]).parent for p in graph["packages"] if p["name"] == "v8"), None)
    if crate and build.drive.lower() != crate.drive.lower():
        build.mkdir(parents=True, exist_ok=True)
        sp.run(["pwsh", "-NoProfile", "-Command",
                "New-Item -ItemType Junction -Path $env:RV_LINK -Target $env:RV_CRATE -ErrorAction Stop | Out-Null"],
               check=True, env=dict(os.environ, RV_LINK=str(link), RV_CRATE=str(crate)))


def execute(name, cmd, row):
    artifacts = {}
    cargo = cmd[0] == "cargo" and cmd[1] in ("build", "test", "check", "clippy")
    if cargo:
        row["cargoProfile"] = "release" if "--release" in cmd else "test" if cmd[1] == "test" else "dev"
        cmd = cmd[:2] + ["--message-format=json-render-diagnostics"] + cmd[2:]
        # Keep debug assertions. Omit symbol generation only for verification.
        if "--release" not in cmd and name != "check":
            cmd = cmd[:2] + ["--config", "profile.dev.debug=0"] + cmd[2:]
    row["command"] = cmd
    row.update(compiled=0, fresh=0, link_targets=0, tests=[])
    violation = False
    with sp.Popen(cmd, cwd=ROOT, stdout=sp.PIPE, text=True, encoding="utf8", errors="replace") as proc:
        for line in proc.stdout:
            if cargo and line.startswith("{"):
                try:
                    obj = json.loads(line)
                except ValueError:
                    obj = {}
                if obj.get("reason") == "compiler-artifact":
                    row["fresh" if obj["fresh"] else "compiled"] += 1
                    exe = obj.get("executable")
                    if exe:
                        row["link_targets"] += int(not obj["fresh"])
                        if "ruvue-cli" in obj["package_id"] and Path(exe).is_file():
                            artifacts[exe] = hashlib.sha256(Path(exe).read_bytes()).hexdigest()
                    continue
                if obj.get("reason") in ("build-finished", "build-script-executed"):
                    continue
            if name.endswith("-tree"):
                pattern = (r"^cssparser(?:-color)? " if name == "runtime-tree"
                           else r"^(?:ruvue-backend-slint|(?:i-)?slint(?:-[^ ]+)? )")
                violation |= bool(re.match(pattern, line))
                continue
            if line.startswith("test ") and " ... " in line:
                row["tests"].append(line.strip())
            print(line, end="")
        if artifacts:
            row["cli_artifacts"] = artifacts
        if proc.wait() != 0 or violation:
            raise RuntimeError(f"{name} failed (exit {proc.returncode}, dependency violation {violation})")
    return artifacts


def verify_revision(root, revision):
    if (output("git", "-C", str(root), "rev-parse", "HEAD") != revision
            or output("git", "-C", str(root), "status", "--porcelain")):
        raise RuntimeError(f"Full validation requires a clean, unchanged checkout at {revision}: {root}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--level", choices=["Core", "L0", "L1", "L2", "L3", "L4"], default=None)
    parser.add_argument("--ci-shard")
    parser.add_argument("--ci-domain", action="append", default=[], choices=["template", "css", "web", "runtime"])
    parser.add_argument("--package", action="append", default=[])
    parser.add_argument("--base")
    parser.add_argument("--css-case", action="append")
    parser.add_argument("--case", choices=["inline","boxes","vectors","edges","baselines","groups","editors","controls"])
    parser.add_argument("--report", type=Path, default=ROOT / "target/verification/report.json")
    for flag in ("native", "web-parity", "browser-only", "plan", "reuse"):
        parser.add_argument("--" + flag, action="store_true")
    args = parser.parse_args()
    if args.level is None:
        args.level = "Core" if args.native or args.web_parity else "L1"
    if args.ci_domain and not (args.level == "Core" and args.browser_only
                               or args.level == "L2" and args.package):
        parser.error("CI domains require explicit L2 packages or Core browser coverage")
    if args.browser_only and args.level != "Core":
        parser.error("--browser-only is for Core PR browser checks")
    if args.css_case:
        if args.level not in ("L1", "L2") or args.case:
            parser.error("--css-case requires L1/L2 and cannot be combined with --case")
        if args.level == "L1" and not (args.package or args.base):
            args.package = ["ruvue-css"]
    if (args.base or args.package or args.case) and args.level not in ("L1", "L2"):
        parser.error("Selection requires L1 or L2")
    if args.base and args.package:
        parser.error("Choose either an explicit package or a Git base")
    if args.level == "L0" and (args.native or args.web_parity):
        parser.error("L0 is static only")
    if args.case and args.level == "L1" and not (args.base or args.package):
        args.package = ["ruvue-backend-ruvis"]
    if sys.flags.optimize or os.environ.get("PYTHONOPTIMIZE"):
        parser.error("Verification requires Python assertions")
    start = time.perf_counter()
    meta = json.loads(output("cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"))
    if args.ci_shard:
        from ci_desktop import SHARDS, selected, check_targets
        check_targets(meta)
        if args.level not in ("L3", "L4") or args.ci_shard not in SHARDS or not os.getenv("GITHUB_ACTIONS"):
            parser.error("Desktop shards require full GitHub verification")
    level, steps = plan(args, meta)
    if args.ci_shard:
        steps = selected(steps, args.ci_shard, level)
    report = dict(requested=args.level, level=level, revision=output("git", "rev-parse", "HEAD"),
                  stages=[dict(name=n, command=c, status="pending") for n,c in steps],
                  deferred=["Cross-platform matrix", "Hardware GPU and system IME"])
    if args.ci_shard:
        report["shard"] = args.ci_shard
    report["dirty"] = bool(output("git", "status", "--porcelain"))
    report["base"] = args.base
    report["skipped"] = sorted({name for name, _ in plan(
        argparse.Namespace(**{**vars(args), "level": "L4", "ci_domain": []}), meta)[1]} - {name for name, _ in steps})
    if level != "L4":
        report["deferred"].append("L4 release")
    if level not in ("L3", "L4"):
        report["deferred"].append("L3 full integration")
    if args.plan:
        print(json.dumps(report, indent=2))
        return
    args.report.parent.mkdir(parents=True, exist_ok=True)
    def save():
        report["seconds"] = round(time.perf_counter() - start, 3)
        tmp = args.report.with_name(args.report.name + f".{os.getpid()}.tmp")
        tmp.write_text(json.dumps(report, indent=2), encoding="utf8")
        tmp.replace(args.report)
    save()
    if level in ("L3", "L4"):
        registry = os.getenv("RUVUE_VERIFY_REGISTRY") == "1"
        if not registry and (not os.getenv("RUVIS_PATH") or not Path(os.environ["RUVIS_PATH"]).is_dir()):
            raise SystemExit("Full validation requires a pinned RUVIS_PATH. See docs/verification.zh-CN.md")
        renderer = None if registry else Path(os.environ["RUVIS_PATH"]).resolve()
        report["renderer"] = registry_revision() if registry else renderer_revision(renderer)
        if report["renderer"] != json.loads((ROOT / "tools/ci-baseline.json").read_bytes())["renderer"]:
            raise RuntimeError("Unexpected Ruvis revision")
        report["revision_verified"] = False
        save()
        verify_revision(ROOT, report["revision"])
    prior = {}
    if level in ("L3", "L4") and os.getenv("RUVUE_FP") == "1":
        from ci_fingerprint import LOG, STATE, read
        state = read(STATE)
        if level == "L4" and (args.ci_shard == "rust" or "desktop" in state["matches"]):
            for manifest in ("Cargo.toml", "crates/ruvue-v8/Cargo.toml"):
                sp.run(["cargo", "fetch", "--locked", "--manifest-path", manifest], cwd=ROOT, check=True)
        if "desktop" in state["matches"] and not args.ci_shard:
            original = read(LOG / "source-l3.json")
            prior = {s["name"]: s for s in original["stages"]}
            expected = [s["name"] for s in report["stages"] if s["name"] not in ("release", "packaging")]
            if (list(prior) != expected or original["revision"] != report["revision"]
                    or original["renderer"] != report["renderer"]):
                raise RuntimeError("L3 stage or revision mismatch")
            report["receipt"] = state["source"]
    failures = []
    workspace = standalone = {}
    for row in report["stages"]:
        name, cmd = row["name"], row["command"]
        if name in prior:
            source = prior[name]
            row.update(source, seconds=0, originalSeconds=source["seconds"], receipt=report["receipt"],
                       compiled=0, fresh=0, link_targets=0)
            print(name, "verified L3 receipt", report["receipt"], flush=True)
            continue
        print("+", *cmd, flush=True)
        before = time.perf_counter()
        row["status"] = "failed"
        try:
            if (name == "cli" and len(workspace) > 1 and workspace == standalone
                    and any(Path(p).stem == "ruvue" for p in workspace)):
                row.update(status="reused", evidence="identical CLI artifacts in workspace")
                continue
            key = key_for(cmd) if name == "modules" and args.reuse else None
            if key:
                path = ROOT / "target/verification/passed" / key
                if path.is_file() and path.read_text() == key:
                    row.update(status="reused", evidence=key)
                    continue
            if name in ("lint", "module-lint", "v8"):
                prepare_v8(meta, name == "v8")
            if name == "hosts" and args.ci_shard:
                from ci_desktop import HOSTS, INDEX, read
                import ci_host_tests
                proof = read(INDEX)["tests"]
                if proof and os.getenv("RUVUE_TEST_DOWNLOAD") == "success":
                    row["hostBuild"] = "shared"
                    artifacts = ci_host_tests.run(HOSTS, args.ci_shard, proof, row)
                else:
                    print("::warning::Shared CLI harnesses unavailable, rebuilding this group")
                    row["hostBuild"] = "cargo"
                    artifacts = execute(name, cmd, row)
            else:
                artifacts = execute(name, cmd, row)
            if name == "workspace":
                workspace = artifacts
            if name == "cli-artifacts":
                standalone = artifacts
            if key and key_for(cmd) == key:
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(key)
            row["status"] = "passed"
        except RuntimeError as error:
            if not os.getenv("GITHUB_ACTIONS") or level not in ("L3", "L4"):
                raise
            row["error"] = str(error)
            failures.append(name)
            print(f"::error::{name} failed. Collecting the remaining evidence.", flush=True)
        finally:
            row["seconds"] = round(time.perf_counter()-before, 3)
            save()
            print(name, row["status"], row["seconds"], "s", flush=True)

    if level in ("L3", "L4"):
        verify_revision(ROOT, report["revision"])
        if registry:
            if registry_revision() != report["renderer"]:
                raise RuntimeError("Registry renderer changed")
        elif renderer_revision(renderer) != report["renderer"]:
            raise RuntimeError("Bundled renderer changed")
        report["revision_verified"] = True
        save()
        if failures:
            raise SystemExit("Failed stages: " + ", ".join(failures))


if __name__ == "__main__":
    main()
