"""Build the same offline packs on independent Windows jobs. Never issue test results here."""
import os
from pathlib import Path
import re
import runpy
import sys
import time

from run import HERE, negative_checks, NEGATIVE_CASES, browser_inputs, chunks, cohorts, plan, prepare_pack
from ci_desktop import SHARED, check_inputs, current_state
from ci_fingerprint import BUILT, OUT, POOL, digest, read, require, restore_pool, save, stage_hosts

SEED = OUT / "css-seed"
WORK = OUT / "css-batch" / "prepare"
BINS = ("preview", "scripts", *(f"rust-{n}" for n in range(7)))


def assignments(inputs, cases):
    jobs = {name: [] for name in BINS}
    jobs["preview"].append(("v8", None, inputs))
    for target, selected in cohorts(inputs, cases):
        if target == "script":
            jobs["preview"].append(("quickjs", None, selected))
        for index, (_, chunk) in enumerate(chunks(selected)):
            name = f"rust-{index % 7}" if target == "rust" else "scripts"
            jobs[name].append(("quickjs" if target == "script" else "v8", target, chunk))
    return jobs


def snapshot():
    # Run once alongside the CLI build. Only documents are transferred to the compilers.
    # Transfer fresh same-run references only for cases without live paint callbacks.
    seal = runpy.run_path(str(HERE.parent / "css-seal.py"))
    seal["OUT"].mkdir(parents=True, exist_ok=True)
    seal["fixtures"]()
    cases, _ = plan([])
    SEED.mkdir()
    browser = Path(os.environ["ProgramFiles"]) / "Google/Chrome/Application/chrome.exe"
    report = dict(inputs={})
    start = time.monotonic()
    inputs, paints = browser_inputs(browser, cases, SEED, report)
    portable = {k: report["inputs"][k] for k, spec in cases.items()
                if spec["runner"] in ("relations", "series", "scenario")}
    require(not set(portable).intersection(paints), "Cannot transfer a live paint callback")
    save(SEED / "references.json", dict(inputs=portable, chrome=report["chrome"],
         profile=report["visualProfile"], seconds=time.monotonic()-start))
    save(SEED / "inputs.json", inputs)


def negative():
    identity = check_inputs()
    keys = current_state().get("keys")
    # If the environment cannot be identified the batch job reruns these locally.
    require(os.environ["GITHUB_JOB"] == "desktop-negative" and __debug__, "Invalid negative job")
    os.environ["RUVUE_CSS_HOST_LOG"] = str(OUT / "negative.hosts.jsonl")
    results = negative_checks(SHARED / "release/ruvue.exe", NEGATIVE_CASES, OUT, SEED) if keys else {}
    require(check_inputs() == identity, "Changed CLI during rejection checks")
    save(OUT / "negative.json", dict(identity=identity, keys=keys, results=results))


def marker():
    return Path(os.environ["RUNNER_TEMP"]) / ("css-producer-" + os.environ["GITHUB_RUN_ID"])


def compile_part(name):
    require(os.environ["GITHUB_JOB"] == "css-compile", "Unexpected compiler job")
    marker().touch()
    start = time.monotonic()
    identity = check_inputs(True)
    cases, _ = plan([])
    inputs = read(SEED / "inputs.json")
    require([i["id"] for i in inputs] == list(cases), "Unexpected seed inventory")
    WORK.mkdir(parents=True)
    jobs = assignments(inputs, cases)[name]
    units = []
    for engine, target, chunk in jobs:
        slot = WORK.parent / ("static-slot" if target else "slot")
        pack, _ = prepare_pack(SHARED / "debug/ruvue.exe", chunk, slot, WORK, engine, target)
        hosts = pack["hosts"]
        require(len(hosts) == 1 if target else bool(hosts), "Missing prepared host")
        stage_hosts(hosts)
        units.extend(dict(key=h["cache"]["key"], seconds=h["buildUs"]/1e6,
                          prior=bool(h["cache"].get("verifiedPool")), rebuilt=len(h["rebuilt"]))
                     for h in hosts)
    save(BUILT / "receipt.json", dict(identity=identity, part=name, job=os.environ["GITHUB_JOB"],
         keys=current_state().get("keys"),
         units=units, seconds=time.monotonic()-start, files={p.name: digest(p.read_bytes()) for p in BUILT.iterdir()}))


def check_pack(directory, keys, expected, prior_icu):
    require(all(re.fullmatch(r"[0-9a-f]{32}", k) for k in keys), "Invalid host key")
    names = {k + suffix for k in keys for suffix in (".exe", ".json")}
    require(set(expected) == names | {"icudtl.dat"}, "Incomplete pack")
    icu = digest((directory / "icudtl.dat").read_bytes())
    require(icu == expected["icudtl.dat"] and prior_icu in (None, icu),
            "Changed or mixed ICU data across host packs")
    for key in keys:
        require(read(directory / (key + ".json")).get("icudtl.dat") == icu,
                "Host index does not match shared ICU data")
    return icu


def collect():
    # Hosted Windows images can share a computer name. Require independent jobs
    # and a clean runner workspace, then verify Worker IDs in the Actions logs.
    require(os.environ["GITHUB_JOB"] == "desktop-batch" and not marker().exists(), "Shared producer workspace")
    identity = check_inputs(True)
    seen = set()
    keys_expected = current_state().get("keys")
    if not keys_expected:
        require(not POOL.exists(), "Unidentified host pool")
        print("::warning::Missing environment fingerprint, recompiling all hosts on the replay runner")
    receipts = {}
    icu = None
    for name in BINS:
        directory = OUT / "incoming" / ("css-pack-" + name)
        receipt = read(directory / "receipt.json")
        require(receipt["identity"] == identity and receipt["part"] == name
                and receipt["job"] == "css-compile", f"Wrong host producer for {name}")
        require(receipt["keys"] == keys_expected, f"Wrong environment for {name}")
        keys = [u["key"] for u in receipt["units"]]
        require(keys and len(set(keys)) == len(keys) and not seen.intersection(keys), "Overlapping host packs")
        expected = receipt.pop("files")
        icu = check_pack(directory, keys, expected, icu)
        if keys_expected:
            restore_pool({p.name: p.read_bytes() for p in directory.iterdir() if p.name != "receipt.json"}, expected)
        seen.update(keys)
        receipts[name] = receipt
    require(POOL.is_dir() == bool(keys_expected), "Unexpected host pool state")
    save(OUT / "cross-runner.json", dict(consumer=os.environ["GITHUB_JOB"], producers=receipts))


if __name__ == "__main__":
    part = sys.argv[1]
    if part == "snapshot":
        snapshot()
    elif part == "negative":
        negative()
    elif part == "collect":
        collect()
    else:
        compile_part(part)
