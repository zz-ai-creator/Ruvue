"""Partition the existing L3/L4 stage plan. Only the joined report can pass ci_evidence."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

from ci_fingerprint import (BASE, BUILT, CLI, LOG, OUT, REF, ROOT, STATE, digest,
                            fingerprints, read, require, save)

HOSTS = {
    "hosts": ("cli", "cache", "diagnostics", "events", "signatures"),
    "views": ("rust_views", "tag_contracts"),
    "native": ("ruvis", "ruvis_visual", "native_examples"),
}


def host_flags(name):
    return (["--bins"] if name == "hosts" else []) + [arg for test in HOSTS[name] for arg in ("--test", test)]


def check_targets(metadata):
    package, = [p for p in metadata["packages"] if p["name"] == "ruvue-cli"]
    actual = [t["name"] for t in package["targets"] if "test" in t["kind"]]
    require(sorted(actual) == sorted(t for group in HOSTS.values() for t in group),
            "Update host partitions for changed CLI test targets")
    require(all(t["kind"] in (["bin"], ["test"], ["custom-build"]) or not t["test"]
                for t in package["targets"]), "Unassigned CLI test target")


SHARDS = {
    "build": {"cli-build"},
    "rust": {"format", "workspace-tree", "runtime-tree", "features", "lint", "default-lint",
             "workspace", "cli-artifacts", "cli", "packaging", "release"},
    **{k: {"hosts"} for k in HOSTS},
    "runtime": {"runtime-probes", "joint-default", "joint-full", "image-loader"},
    "warm": {"warm-view"},
    "web": {"desktop"},
    "css": {"desktop"},
    "geometry": {"desktop"},
    "interaction": {"desktop"},
    "css-core": {"stability", "inline", "parity", "desktop"},
    "batch": {"desktop", "css-batch-contract"},
}
EARLY = {"rust", *HOSTS, "runtime", "warm"}
SHARED = OUT / "shared"
INDEX = LOG / "inputs.json"
PART = OUT / "part"


def selected(steps, shard, level):
    expected = SHARDS[shard] - ({"packaging", "release"} if level == "L3" else set())
    result = [(n, c) for n, c in steps if n in expected]
    require(len(result) == len(expected) and {n for n, _ in result} == expected, "Wrong shard plan")
    if shard in HOSTS:
        command = result[0][1].copy()
        split = command.index("--")
        command[split:split] = host_flags(shard)
        return [("hosts", command)]
    return result


def copy(src, dest):
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(src, dest)


def identity(early=False):
    return dict(run=os.environ["GITHUB_RUN_ID"], revision=os.environ["GITHUB_SHA"],
                renderer=os.environ["RUVUE_PIN"], level=os.environ["LEVEL"],
                cli={profile: digest((SHARED / profile / "ruvue.exe").read_bytes())
                     for profile in (("debug",) if early else ("debug", "release"))})


def execute(name, path):
    subprocess.run([sys.executable, "tools/verify.py", "--level", os.environ["LEVEL"],
                    "--ci-shard", name, "--report", path], check=True,
                   env=dict(os.environ, RUVUE_PART=name))


def binding():
    return {k: os.environ[k] for k in ("GITHUB_RUN_ID", "GITHUB_SHA", "LEVEL", "RUVUE_PIN")}


def current_state():
    state = read(STATE)
    require(state["binding"] == binding(), "Desktop inputs belong to another verification")
    if state["matches"]:
        require(time.time() < state["expires"], "Expired receipt. Rerun desktop-build and dependents.")
    return state


def build():
    state = read(STATE)
    state["binding"] = binding()
    save(STATE, state)
    hit = "desktop" in state["matches"]
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf8") as out:
        print("hit=" + str(hit).lower(), file=out)
        print("harnesses=" + str(bool(state.get("keys")) and not hit).lower(), file=out)
        print("pool=" + str((OUT / "fp-pool").is_dir()).lower(), file=out)
    if hit:
        return
    start = time.time()
    with subprocess.Popen([sys.executable, "tools/css-compat/batch/pool.py", "snapshot"]) as seed:
        execute("build", LOG / "build.json")
        require(seed.wait() == 0, "CSS compilation inputs failed")
    copy(OUT / "debug/ruvue.exe", SHARED / "debug/ruvue.exe")
    import ci_host_tests
    tests = ci_host_tests.build(HOSTS) if state.get("keys") else None
    save(INDEX, dict(identity=identity(True), started=start, seconds=time.time()-start, tests=tests,
                     references=digest((OUT / "css-seed/references.json").read_bytes())))


def release():
    early = check_inputs(True)
    start = time.time()
    state = current_state()
    if "shell" not in state["matches"]:
        subprocess.run(["cargo", "build", "--locked", "-p", "ruvue-cli", "--release"], check=True)
    else:
        require(digest(CLI.read_bytes()) == state["cli"], "Restored CLI changed")
    copy(CLI, SHARED / "release/ruvue.exe")
    require(early == identity(True), "Changed debug CLI during release build")
    save(LOG / "release.json", dict(identity=identity(), seconds=time.time()-start))


def check_inputs(early=False):
    debug = read(INDEX)["identity"]
    require(identity(True) == debug, "Wrong run, checkout or debug CLI")
    expected = debug if early else read(LOG / "release.json")["identity"]
    require(identity(early) == expected, "Wrong run, checkout or shared CLI")
    keys = current_state().get("keys")
    if keys:
        require(fingerprints() == keys, "Different runner environment or build inputs")
    return expected


def worker(name):
    require(name in SHARDS and name != "build", "Unknown desktop partition")
    identity_before = check_inputs(name in EARLY)
    PART.mkdir(exist_ok=True)
    if name == "warm":
        # The isolated view test patches Ruvis in an offline copy of this example.
        # Populate its locked registry inputs explicitly on a clean Windows runner.
        subprocess.run(["cargo", "fetch", "--locked", "--manifest-path", "examples/rust-app/Cargo.toml",
                        "--target", "x86_64-pc-windows-msvc"], cwd=ROOT, check=True)
    if name == "batch" and current_state().get("keys"):
        os.environ["RUVUE_BATCH_REFERENCES"] = read(INDEX)["references"]
        proof = read(OUT / "negative.json")
        require(proof["identity"] == identity_before and proof["keys"] == current_state()["keys"],
                "Wrong viewport rejection producer")
        os.environ["RUVUE_NEGATIVE_RECEIPT"] = digest((OUT / "negative.json").read_bytes())
    execute(name, PART / "report.json")
    require(identity_before == identity(name in EARLY), "Shared CLI changed")
    if "desktop" in SHARDS[name]:
        copy(OUT / "css-seal/desktop.json", PART / "desktop.json")
    if name == "css-core":
        for name in ("lite-behavior.json", "lite-behavior.log"):
            copy(OUT / name, PART / name)
        copy(REF.parent / "report.json", PART / "parity.json")
        if REF.exists():
            shutil.copytree(REF, PART / "references")
    if name == "batch":
        batch = read(PART / "desktop.json")["suite"]["batch"]
        folder = Path(batch["directory"]).resolve()
        require(folder.parent == OUT / "css-batch", "Unexpected batch path")
        from ci_fingerprint import pooled
        cross = read(OUT / "cross-runner.json")
        receipt = read(folder / "report.json")
        from ci_evidence import visual_receipts
        visual_receipts(receipt, read(ROOT / "tools/css-compat/native-goldens.json"))
        hosts = list(pooled(receipt))
        packs = receipt["generated"]["packs"]
        names = [case for pack in packs for case in pack["cases"]]
        require(len(names) == len(set(names)) and set(names) == set(receipt["inputs"])
                and [list(p["cases"]) for p in packs] ==
                [list(reversed(h["cases"])) for h in receipt["generated"]["hosts"]],
                "Incomplete or reordered generated packs")
        expected = {unit["key"] for group in cross["producers"].values() for unit in group["units"]}
        used = [h["cache"]["key"] for h in hosts if h["cache"].get("verifiedPool")]
        require(len(set(used)) == len(used) and set(used) <= expected, "Unknown or duplicate pooled host")
        cross.update(hits=len(used), total=len(hosts), misses=sorted(expected-set(used)),
                     rebuilt=sum(len(h["rebuilt"]) for h in hosts))
        save(PART / "cross-runner.json", cross)
        print(f"Cross-runner hosts: {len(used)}/{len(hosts)}, rebuilt units: {cross['rebuilt']}", flush=True)
        if os.getenv("GITHUB_REF") == "refs/heads/codex/fp-verification" and os.getenv("GITHUB_EVENT_NAME") == "push":
            require(expected and set(used) == expected and len(used) == len(hosts) and not cross["rebuilt"],
                    "Performance experiment requires every transferred host to be reused")
        copy(folder / "report.json", PART / "batch.json")
        copy(folder / "font-prime/alphabet.png", PART / "prime.png")
        save(PART / "hosts.json", {p.name: digest(p.read_bytes()) for p in BUILT.iterdir()})
    save(PART / "identity.json", identity_before)


def combine(reports, expected, stages):
    require(set(reports) == set(SHARDS), "Incomplete partition set")
    rows = {}
    for name, report in reports.items():
        require(report["shard"] == name and report["revision_verified"] and not report["dirty"]
                and all(report[k] == expected[k] for k in ("revision", "renderer", "level")),
                "Unverified shard " + name)
        actual = [s["name"] for s in report["stages"]]
        require(actual == [s for s in stages if s in SHARDS[name]], "Wrong stages in " + name)
        for row in report["stages"]:
            label = row["name"]
            require(row["status"] == "passed" or label == "cli" and row["status"] == "reused",
                    "Failed stage " + label)
            if label == "hosts":
                command = row["command"]
                require(command[command.index("ruvue-cli")+1:] ==
                        host_flags(name) + ["--", "--ignored", "--test-threads=1"], "Host selection drift")
            if label in ("desktop", "hosts"):
                joint = rows.setdefault(label, dict(name=label, status="passed", parts={}, tests=[],
                                                     seconds=0, command=[]))
                if label == "hosts" and "testCommands" in row:
                    joint.setdefault("testCommands", {})[name] = row["testCommands"]
                    joint.setdefault("binaryHashes", {})[name] = row["binaryHashes"]
                if label == "hosts":
                    joint.setdefault("hostBuild", {})[name] = row.get("hostBuild")
                joint["parts"][name] = row["seconds"]
                joint["seconds"] += row["seconds"]
                joint["tests"].extend(row["tests"])
                joint["command"].append(row["command"])
            else:
                require(label not in rows, "Duplicate stage " + label)
                rows[label] = row
    require(set(rows["hosts"]["parts"]) == set(HOSTS), "Missing native checks")
    require(set(rows["desktop"]["parts"]) == {k for k, v in SHARDS.items() if "desktop" in v}, "Missing desktop substage")
    return [rows[s] for s in stages]


def join():
    expected = check_inputs()
    parts = {n: OUT / "parts" / ("desktop-group-" + n) for n in SHARDS if n != "build"}
    reports = {"build": read(LOG / "build.json")}
    desktop = {}
    for name, path in parts.items():
        require(read(path / "identity.json") == (identity(True) if name in EARLY else expected), "Different shard inputs")
        reports[name] = read(path / "report.json")
        if "desktop" in SHARDS[name]:
            data = read(path / "desktop.json")
            require(data["part"] == name and data["revision"] == expected["revision"]
                    and data["renderer"] == expected["renderer"] and not data["core"]
                    and data["cli_sha256"] == expected["cli"]["release"], "Different desktop CLI")
            desktop[name] = data
    stages = read(BASE)["stages"]
    if expected["level"] == "L4":
        stages[-1:-1] = ["packaging", "release"]
    rows = combine(reports, expected, stages)
    import ci_host_tests
    for group in HOSTS:
        ci_host_tests.validate(HOSTS, group, read(INDEX)["tests"], reports[group]["stages"][0])
    final = desktop["css"]
    final.pop("part")
    final["probes"] = [probe for name in ("geometry", "css", "interaction")
                       for probe in desktop[name]["probes"]]
    require(desktop["css-core"].get("webWorkspace") is True, "Missing locked Web workspace tests")
    final["webWorkspace"] = True
    final["lifecycle"] = desktop["web"]["lifecycle"]
    suite = final["suite"]
    seal = desktop["batch"]["suite"]
    batch = seal["batch"]
    contracts = ROOT / "tools/css-compat/cases.json"
    groups = read(contracts)
    passed = suite["passed"] + batch["groups"]
    require(len(passed) == len(set(passed)) and set(passed) == set(groups)
            and set(batch["groups"]) == {k for k, v in groups.items() if v != "isolated"}
            and seal["contracts_sha256"] == suite["contracts_sha256"] == digest(contracts.read_bytes())
            and batch["cli"] == expected["cli"]["debug"], "Incomplete or overlapping CSS groups")
    suite.update(batch=batch, passed=list(groups))
    save(OUT / "css-seal/desktop.json", final)
    save(OUT / "css-gates/summary.json", suite)
    folder = Path(batch["directory"]).resolve()
    require(folder.parent == OUT / "css-batch", "Unexpected receipt directory")
    copy(parts["batch"] / "batch.json", folder / "report.json")
    copy(parts["batch"] / "prime.png", folder / "font-prime/alphabet.png")
    copy(parts["batch"] / "hosts.json", LOG / "hosts.json")
    copy(parts["batch"] / "cross-runner.json", LOG / "cross-runner.json")
    from api_lite_report import verify_pair
    core = parts["css-core"]
    verify_pair((core / "lite-behavior.json").read_bytes(), (core / "lite-behavior.log").read_bytes())
    for name in ("lite-behavior.json", "lite-behavior.log"):
        copy(core / name, OUT / name)
    copy(core / "parity.json", REF.parent / "report.json")
    if (parts["css-core"] / "references").exists():
        shutil.copytree(parts["css-core"] / "references", REF, dirs_exist_ok=True)
    copy(SHARED / "release/ruvue.exe", CLI)
    report = reports["build"].copy()
    report.pop("shard")
    report.update(stages=rows, skipped=[s for s in ("packaging", "release") if s not in stages],
                  seconds=round(time.time()-read(INDEX)["started"], 3),
                  partitions={n: r["seconds"] for n, r in reports.items()})
    report["testBuild"] = read(INDEX)["tests"]
    report["partitions"]["build"] = read(INDEX)["seconds"]
    report["partitions"]["release-cli"] = read(LOG / "release.json")["seconds"]
    save(LOG / "report.json", report)


if __name__ == "__main__":
    task = sys.argv[1]
    if task == "build":
        build()
    elif task == "release":
        release()
    elif task == "reuse":
        from api_lite_report import verify_pair
        verify_pair((OUT / "lite-behavior.json").read_bytes(), (OUT / "lite-behavior.log").read_bytes())
        state = current_state()
        require("desktop" in state["matches"] and fingerprints() == state["keys"]
                and digest(CLI.read_bytes()) == state["cli"], "Stale desktop receipt")
        subprocess.run([sys.executable, "tools/verify.py", "--level", os.environ["LEVEL"]], check=True)
        require(current_state() == state and digest(CLI.read_bytes()) == state["cli"],
                "Restored CLI or receipt changed during verification")
    elif task == "join":
        join()
    else:
        worker(task)
