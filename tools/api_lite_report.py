"""Report Lite case coverage per API, never infer behavior from a public name."""
import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

DOC = Path(__file__).resolve().parents[1] / "docs/architecture/api-inventory.zh-CN.md"


SOURCE = DOC.parents[2] / "apps/cli/src"

STATUS = {"部分": "partial", "支持": "supported", "计划": "planned", "候选": "candidate",
          "暂缓": "deferred", "范围外": "out_of_scope", "不支持": "unsupported", "原生": "native"}


def unique(pairs):
    result = {}
    for key, value in pairs:
        if not key or key in result:
            raise ValueError(f"invalid or duplicate key {key!r}")
        result[key] = value
    return result


LITE_POLICY = json.loads((SOURCE / "lite-policy.json").read_bytes(), object_pairs_hook=unique)


def platform_matrix():
    # Accept only the exact declarations in the pinned Ruvis capability function.
    # New expressions need an explicit review instead of defaulting to all systems.
    source = (DOC.parents[2] / "vendor/ruvis/crates/ruvis/src/desktop.rs").read_text(encoding="utf8")
    body = source.split("pub const fn capabilities() -> DesktopCapabilities {", 1)[1].split("\n}", 1)[0].strip()
    if not body.startswith("DesktopCapabilities {") or not body.endswith("}"):
        raise ValueError("review capability selection")
    fields = unique(tuple(x.strip().split(": ", 1)) for x in body.split("{", 1)[1][:-1].split(",") if x.strip())
    if set(fields) != {"popup", "tray", "cursor", "work_area", "frame", "properties", "icon", "taskbar", "topmost", "hidden_frame"}:
        raise ValueError("review new desktop capabilities")
    return {os: {k: {'cfg!(windows) || cfg!(target_os = "macos")': os in ("windows", "macos"),
                     "cfg!(windows)": os == "windows", "true": True, "false": False}[v]
                 for k, v in fields.items()} for os in ("windows", "linux", "macos")}


def inventory():
    for line in DOC.read_text(encoding="utf8").splitlines():
        if not line.startswith(("| [", "| native |")):
            continue
        module, owner, status, keys, _ = (x.strip() for x in line.split("|")[1:-1])
        module = module.split("]")[0].lstrip("[")
        for key in re.findall(r"`([^`]+)`", keys):
            yield key, dict(module=module, owner=owner, status=status,
                            auditStatus=STATUS[status], decision="deny",
                            score=None, state="未测" if status in {"部分", "计划", "候选", "支持"} else "不适用")


def default_plan():
    cases = json.loads(Path(__file__).with_name("lite_cases.json").read_bytes(), object_pairs_hook=unique)
    plan = {}
    for test, members in cases.items():
        if not re.fullmatch(r"[a-zA-Z0-9_:]+", test) or not isinstance(members, list) or not members:
            raise ValueError(f"invalid test {test}")
        for member in members:
            plan.setdefault(member, []).append(test)
    return plan


def report(plan, run):
    items = unique(inventory())
    if not items or not isinstance(plan, dict):
        raise ValueError("invalid inventory or plan")
    inputs = [DOC, SOURCE / "lite-policy.json", SOURCE / "signatures.json",
              SOURCE / "lite.rs", SOURCE / "web_api.rs", Path(__file__),
              DOC.parents[2] / "crates/ruvue-build/src/ruvis-snapshot.sha256"]
    digest = hashlib.sha256(b"\0".join(
        [p.read_bytes().replace(b"\r\n", b"\n") for p in inputs]
        + [json.dumps(plan, sort_keys=True).encode()])).hexdigest()
    results = {}
    if run is not None:
        if (run["digest"] != digest or not re.fullmatch("[0-9a-f]{40}", run["commit"])
                or not run["platform"] or not run["evidence"]):
            raise ValueError("stale plan or missing evidence")
        results = run["results"]
        if not isinstance(results, dict) or results.keys() - plan.keys():
            raise ValueError("unexpected results")
    allowed = LITE_POLICY["allowedMembers"]
    if len(allowed) != len(set(allowed)):
        raise ValueError("duplicate Lite member")
    for full in allowed:
        profile, key = full.split(".", 1)
        row = items[key]
        if (row["auditStatus"] != "partial" or row["module"] == "native"
                or profile != ("electron" if row["module"].startswith("electron/") else "web")):
            raise ValueError(f"unreviewed release {full}")
        row["releasedAs"] = full
    builtin = plan == default_plan()
    if builtin:
        missing = [name for name in allowed if name.split(".", 1)[1] not in plan]
        if missing:
            raise ValueError(f"released members without a registered test group: {missing}")
    for key, cases in plan.items():
        row = items[key]
        if (row["status"] not in {"部分", "支持"} or not isinstance(cases, list) or not cases
                or not all(isinstance(x, str) and x.strip() for x in cases)
                or len(set(cases)) != len(cases)):
            raise ValueError(f"invalid plan for {key}")
        observed = results.get(key, {})
        if (not isinstance(observed, dict) or observed.keys() - set(cases)
                or set(observed.values()) - {"pass", "fail", "skip"}):
            raise ValueError(f"invalid results for {key}")
        passed = sum(v == "pass" for v in observed.values())
        tested = len(observed) - list(observed.values()).count("skip")
        row["evidenceKinds"] = sorted({
            "WPT data" if case in {"urls::tests::url_vectors", "urls::tests::setters"}
            else "simulated desktop" if case.startswith("app::windows::")
            else "Rust subset" for case in cases
        }) if builtin else ["external"]
        row.update(passed=passed, tested=tested, total=len(cases),
                   cases={case: observed.get(case, "not-run") for case in cases})
        if tested == len(cases):
            row.update(score=100 * passed / len(cases), state="已测")
        elif observed:
            row.update(state="不完整")
    return dict(liteContract=LITE_POLICY, digest=digest,
                scoreScope="Pass percentage of registered case groups only. Never full upstream compliance.",
                driverCapabilities=platform_matrix(), run=None if run is None else
                {k: run[k] for k in ("commit", "platform", "evidence")}, members=items)


def measured(stdout):
    """Consume this Cargo invocation only. Never use an archived success for a new run."""
    plan = default_plan()
    expected = {case for cases in plan.values() for case in cases}
    observed = unique((case, result) for case, result in re.findall(
        r"^test (\S+) \.\.\. (ok|FAILED|ignored)(?:, .*)?\r?$",
        stdout.decode("utf8", errors="replace"), re.MULTILINE) if case in expected)
    if observed.keys() != expected or set(observed.values()) != {"ok"}:
        raise ValueError(f"missing, failed or ignored behavior evidence: {sorted(expected - {k for k,v in observed.items() if v == 'ok'})}")
    root = DOC.parents[2]
    commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
    revision = hashlib.sha256()
    for name in ("ruvue-runtime", "ruvue-web"):
        for path in sorted((root / "crates" / name).rglob("*")):
            if path.is_file() and path.suffix in {".rs", ".json", ".toml", ".inc"}:
                revision.update(path.relative_to(root).as_posix().encode() + b"\0" + hashlib.sha256(path.read_bytes()).digest())
    run = dict(digest=report(plan, None)["digest"], commit=commit, platform=sys.platform,
               evidence={"sourceSha256": revision.hexdigest(), "stdoutSha256": hashlib.sha256(stdout).hexdigest(),
                         "method": "Rust unit assertions, including simulated window drivers; URL vectors use WPT data"},
               results={k: {case: "pass" for case in cases} for k, cases in plan.items()})
    data = report(plan, run)
    data["run"]["baseCommit"] = data["run"].pop("commit")
    data["run"]["workingTreeChanges"] = bool(subprocess.check_output(
        ["git", "status", "--porcelain", "--", "crates", "apps/cli", "tools", "vendor/ruvis", "docs/architecture"], cwd=root))
    data["run"]["caseResults"] = {k: observed[k] for k in sorted(observed)}
    if any("releasedAs" in item and item["score"] is None for item in data["members"].values()):
        raise ValueError("unmeasured released member")
    return data


def verify_pair(summary, stdout):
    recorded = json.loads(summary, object_pairs_hook=unique)
    current = measured(stdout)
    # Generated auxiliary files can differ across worktrees, unlike the source hash.
    if not isinstance(recorded["run"]["workingTreeChanges"], bool):
        raise ValueError("invalid source state")
    current["run"]["workingTreeChanges"] = recorded["run"]["workingTreeChanges"]
    if current != recorded:
        raise ValueError("Lite results do not match this log, revision, driver or plan")


def collect(stdout, destination):
    data = measured(stdout)
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.with_suffix(".log").write_bytes(stdout)
    destination.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf8")
    count = len(data["run"]["caseResults"])
    print(f"Lite behavior report: {count} test groups, {len(default_plan())} members, {destination}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generate", action="store_true", help="Regenerate the packaged audit index")
    parser.add_argument("--check", action="store_true", help="Verify the packaged audit index")
    parser.add_argument("--verify", type=Path, help="Check JSON with the sibling .log from this checkout")
    parser.add_argument("--plan", type=Path)
    parser.add_argument("--run", type=Path)
    parser.add_argument("--member", help="Exact, case-sensitive audit key")
    args = parser.parse_args()
    if args.verify:
        verify_pair(args.verify.read_bytes(), args.verify.with_suffix(".log").read_bytes())
        print("Lite evidence verified")
        raise SystemExit()
    if args.run and not args.plan:
        parser.error("--run requires --plan")

    def read(path):
        return json.loads(path.read_text(encoding="utf8"), object_pairs_hook=unique)

    output = report(read(args.plan) if args.plan else default_plan(),
                    read(args.run) if args.run else None)
    if args.generate or args.check:
        if args.plan or args.run or args.member:
            parser.error("index verification requires the built-in case plan")
        index = {key: [row["module"], row["owner"], row["auditStatus"]]
                 for key, row in output["members"].items()}
        generated = json.dumps(index, sort_keys=True, indent=2) + "\n"
        target = SOURCE / "lite-index.json"
        if args.generate:
            target.write_text(generated, encoding="utf8", newline="\n")
        if target.read_text(encoding="utf8") != generated:
            parser.error("stale Lite index, run tools/api_lite_report.py --generate")
        matrix = SOURCE / "lite-platforms.json"
        expected = json.dumps(platform_matrix(), sort_keys=True, indent=2) + "\n"
        if args.generate:
            matrix.write_text(expected, encoding="utf8", newline="\n")
        if matrix.read_text(encoding="utf8") != expected:
            parser.error("stale platform capabilities")
        print(f"{len(index)} audit entries checked")
        raise SystemExit()
    if args.member is not None:
        key = args.member
        if key in LITE_POLICY["allowedMembers"]:
            key = key.split(".", 1)[1]
        output["members"] = {key: output["members"].get(key, {
            "auditStatus": "unknown", "decision": "deny", "score": None,
        })}
    print(json.dumps(output, ensure_ascii=True, indent=2))
