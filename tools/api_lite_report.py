"""Report Lite case coverage per API, never infer behavior from a public name."""
import argparse
import hashlib
import json
import re
from pathlib import Path

DOC = Path(__file__).resolve().parents[1] / "docs/architecture/api-inventory.zh-CN.md"


SOURCE = DOC.parents[2] / "apps/cli/src"
LITE_POLICY = json.loads((SOURCE / "lite-policy.json").read_bytes())

STATUS = {"部分": "partial", "支持": "supported", "计划": "planned", "候选": "candidate",
          "暂缓": "deferred", "范围外": "out_of_scope", "不支持": "unsupported", "原生": "native"}


def unique(pairs):
    result = {}
    for key, value in pairs:
        if not key or key in result:
            raise ValueError(f"invalid or duplicate key {key!r}")
        result[key] = value
    return result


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


def report(plan, run):
    items = unique(inventory())
    if not items or not isinstance(plan, dict):
        raise ValueError("invalid inventory or plan")
    inputs = [DOC, SOURCE / "lite-policy.json", SOURCE / "signatures.json",
              SOURCE / "lite.rs", SOURCE / "web_api.rs"]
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
        row.update(passed=passed, tested=tested, total=len(cases))
        if tested == len(cases):
            row.update(score=100 * passed / len(cases), state="已测")
        elif observed:
            row.update(state="不完整")
    return dict(liteContract=LITE_POLICY, digest=digest, run=None if run is None else
                {k: run[k] for k in ("commit", "platform", "evidence")}, members=items)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generate", action="store_true", help="Regenerate the packaged audit index")
    parser.add_argument("--check", action="store_true", help="Verify the packaged audit index")
    parser.add_argument("--plan", type=Path)
    parser.add_argument("--run", type=Path)
    parser.add_argument("--member", help="Exact, case-sensitive audit key")
    args = parser.parse_args()
    if args.run and not args.plan:
        parser.error("--run requires --plan")

    def read(path):
        return json.loads(path.read_text(encoding="utf8"), object_pairs_hook=unique)

    output = report(read(args.plan) if args.plan else {},
                    read(args.run) if args.run else None)
    if args.generate or args.check:
        index = {key: [row["module"], row["owner"], row["auditStatus"]]
                 for key, row in output["members"].items()}
        generated = json.dumps(index, sort_keys=True, indent=2) + "\n"
        target = SOURCE / "lite-index.json"
        if args.generate:
            target.write_text(generated, encoding="utf8", newline="\n")
        if target.read_text(encoding="utf8") != generated:
            parser.error("stale Lite index, run tools/api_lite_report.py --generate")
        print(f"{len(index)} audit entries checked")
        raise SystemExit()
    if args.member is not None:
        key = args.member
        output["members"] = {key: output["members"].get(key, {
            "auditStatus": "unknown", "decision": "deny", "score": None,
        })}
    print(json.dumps(output, ensure_ascii=True, indent=2))
