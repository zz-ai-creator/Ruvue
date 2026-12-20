"""Compare live script environments against Rust row identities through teardown."""
import argparse
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / "apps/cli/tests/fixtures/rust/mixed/keyed"


def validate(log, clear_first):
    rows = [json.loads(line.removeprefix("ruvue-instances ")) for line in log.splitlines()
            if line.startswith("ruvue-instances ")]
    assert rows and rows[-1]["phase"] == "unmount", rows[-1:]
    changes, actions = [], []
    for record in rows:
        instances = record["instances"]
        keys = {(site, row) for site, row, _, _ in instances}
        assert len(keys) == len(instances)
        ids = sorted(i for _, _, _, i in instances if i is not None)
        assert ids == sorted(record["live"])
        assert sorted(record["owners"]) == sorted(
            [i, [site, row]] for site, row, _, i in instances if i is not None)
        assert len(set(ids)) == len(ids)
        if record["phase"] == "action":
            assert tuple(record["target"]) in keys
            actions.append(record["target"])
        if not changes or changes[-1] != instances:
            changes.append(instances)
    assert len(changes) == (5 if clear_first else 4), changes
    before, removed, restored = changes[:3]
    assert not changes[-1] and len(before) == 4 and len(removed) == 3
    native, = [i for i in before if i[3] is None]
    assert not native[1] and native in removed
    assert all(i in before and i in restored for i in removed)
    if clear_first:
        clear = changes[3]
        assert len(clear) == 2 and all(i in removed for i in clear)
        assert native in clear
    old, = [i for i in before if i not in removed]
    new, = [i for i in restored if i not in removed]
    assert old[:2] == new[:2] and new[2] > old[2] and new[3] > old[3]
    assert actions.count(old[:2]) == 2 and len(actions) == (16 if clear_first else 14)
    # Check the exact phase mix as well as transitions and generation changes.
    assert sum(r["phase"] == "projection" for r in rows) == (32 if clear_first else 28)
    assert len(rows) == (49 if clear_first else 43)
    return dict(transitions=changes, actions=actions, snapshots=len(rows))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True)
    reports = []
    for vm in ("quickjs", "v8"):
        def cli(action, *flags):
            data = subprocess.check_output([args.cli.resolve(), action, "App.rv", "--engine", vm,
                                            "--json", *flags], cwd=FIXTURE)
            (out / f"{vm}-{action}.json").write_bytes(data)
            return json.loads(data)
        original = cli("test", "--scenario", "test.json")
        view = cli("emit")["view"]
        view["mode"] = "inspect"
        assert len(original["steps"]) == 37
        actions = json.loads((FIXTURE / "test.json").read_text())
        for case, steps in (("clear", actions), ("active", actions[:-3])):
            name = f"{vm}-{case}"
            scenario = out / (name + "-steps.json")
            scenario.write_text(json.dumps(steps))
            options = dict(command="test", scenario=str(scenario), scale=1, theme="light")
            p = subprocess.run([original["executable"], json.dumps(options)], cwd=FIXTURE,
                               env=dict(os.environ, RUVUE_INSTANCE_AUDIT="1", RUVUE_VIEW_STDIN="1"),
                               input=json.dumps(view).encode(), capture_output=True, timeout=60)
            (out / f"{name}.log").write_bytes(p.stderr)
            (out / f"{name}.json").write_bytes(p.stdout)
            assert not p.returncode, p.stderr[-500:]
            result = json.loads(p.stdout)
            assert original["steps"][:len(steps)] == result["steps"]
            assert original["events"] == result["events"]
            report = validate(p.stderr.decode(), case == "clear")
            reports.append(report)
            print(name, report["snapshots"], len(report["actions"]), flush=True)
    assert reports[:2] == reports[2:]
    (out / "report.json").write_text(json.dumps(reports, indent=2))


if __name__ == "__main__":
    main()
