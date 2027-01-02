"""Windows Verification receipts. Only Actions authenticates the source run and ZIP."""
import ctypes
import datetime as dt
import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
import urllib.request
import urllib.error
import zipfile

from ci_evidence import BASE, ROOT, check, read, require, visual_receipts

OUT = ROOT / "target"
LOG = OUT / "verification"
PACK = OUT / "fp-out"
REF = OUT / "css-parity/reference-cache"
CLI = OUT / "release/ruvue.exe"
STATE = LOG / "fingerprints.json"
ARTIFACT = "desktop-fp-v2"
BUILT = OUT / "fp-built"
WORKFLOW = ".github/workflows/verification.yml"
POOL = OUT / "fp-pool"
LIMIT = 512 * 1024 * 1024


def digest(data):
    return hashlib.sha256(data).hexdigest()


def key(value):
    return digest(json.dumps(value, sort_keys=True).encode())


def save(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2), encoding="utf8")


def fingerprints():
    def command(*args):
        return subprocess.check_output(args, cwd=ROOT).decode().strip()

    env = os.environ
    fonts = read(LOG / "windows-fonts.json")
    chrome = Path(env["ProgramFiles"]) / "Google/Chrome/Application/chrome.exe"
    visual = dict(image=env["ImageVersion"], profile=env["RUVUE_VISUAL_PROFILE"],
                  browser=digest(chrome.read_bytes()), version=env["CHROME_VERSION"],
                  dpi=ctypes.windll.user32.GetDpiForSystem(), zone=time.tzname,
                  fonts=fonts, python=sys.version, packages=command(sys.executable, "-m", "pip", "freeze"),
                  parity=digest((ROOT / "tools/css-parity.py").read_bytes()))
    require(visual["dpi"] and visual["image"] and visual["version"] and fonts["fonts"], "Unknown desktop")
    tools = dict(visual=visual, toolchain=command("rustc", "-vV"), cargo=command("cargo", "-Vv"),
                 node=command("node", "-v"), npm=command("npm.cmd", "-v"),
                 root=str(ROOT), arch=env["RUNNER_ARCH"], renderer=env["RUVUE_PIN"], skia=env["RUVUE_SKIA_SHA256"],
                 settings={k: env.get(k) for k in ("CARGO_INCREMENTAL", "CARGO_PROFILE_DEV_DEBUG",
                           "RUSTFLAGS", "RUSTC_WRAPPER", "CARGO_BUILD_TARGET", "CARGO_ENCODED_RUSTFLAGS",
                           "RUVIS_ICU_PROFILE", "RUVIS_ICU_LANGUAGES",
                           "RUVUE_CI_CHROME", "RUVUE_VERIFY_REGISTRY", "RUVIS_PATH")})
    tools["profiles"] = {k: v for k, v in env.items() if k.startswith("CARGO_PROFILE_")}
    # Include all tracked build inputs, even emit templates and build scripts.
    tree = command("git", "ls-files", "-s", "-z", "--", ".", ":(exclude)docs/media",
                   ":(exclude)tools/css-compat")
    require(tree and env["RUVUE_PIN"] == fonts["renderer"], "Incomplete source identity")
    return dict(chrome=key(visual), shell=key([tree, tools]), desktop=key([env["GITHUB_SHA"], tools]))


def trusted(run, repo, now):
    return (run["event"] == "push" and run["status"] == "completed" and run["conclusion"] == "success"
            and run["path"] == WORKFLOW and run["head_repository"]["full_name"] == repo
            and re.fullmatch(r"main|release/[0-9]+\.[0-9]+", run["head_branch"]) is not None
            and 0 <= (now - dt.datetime.fromisoformat(run["created_at"].replace("Z", "+00:00"))).total_seconds() < 86400 * 3)


def request(path):
    return urllib.request.Request("https://api.github.com/repos/" + os.environ["GITHUB_REPOSITORY"] + path,
                                  headers={"Authorization": "Bearer " + os.environ["GH_TOKEN"]})


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def api(path):
    with urllib.request.build_opener(NoRedirect).open(request(path), timeout=15) as response:
        return json.load(response)


def unpack(content, expected, limit=LIMIT):
    require(expected == "sha256:" + digest(content), "Wrong Actions archive digest")
    with zipfile.ZipFile(io.BytesIO(content)) as archive:
        names = archive.namelist()
        require(len(names) == len(set(names)) and sum(x.file_size for x in archive.infolist()) <= limit,
                "Duplicate or oversized receipt")
        return {name: archive.read(name) for name in names}


def download(artifact, limit=LIMIT):
    url = "/actions/artifacts/" + str(artifact["id"]) + "/zip"
    try:
        urllib.request.build_opener(NoRedirect).open(request(url), timeout=15).close()
    except urllib.error.HTTPError as redirect:
        if redirect.code != 302 or not redirect.headers["Location"].startswith("https://"):
            raise
        # The signed storage URL receives no repository credentials.
        with urllib.request.urlopen(redirect.headers["Location"], timeout=60) as response:
            require(artifact["size_in_bytes"] <= limit, "Oversized archive")
            return unpack(response.read(limit + 1), artifact["digest"], limit)
    raise ValueError("Expected signed artifact URL")


def candidate():
    repo = os.environ["GITHUB_REPOSITORY"]
    runs = api("/actions/workflows/verification.yml/runs?event=push&status=success&per_page=30")
    now = dt.datetime.now(dt.timezone.utc)
    eligible = [r for r in runs["workflow_runs"] if trusted(r, repo, now)]
    eligible.sort(key=lambda r: r["head_sha"] != os.environ["GITHUB_SHA"])
    for run in eligible[:5]:
        url = "/actions/runs/" + str(run["id"])
        items = api(url + "/artifacts?name=" + ARTIFACT)["artifacts"]
        if not items or items[0]["expired"]:
            continue
        jobs = api(url + "/jobs?per_page=100")["jobs"]
        passed = {job["name"] for job in jobs if job["conclusion"] == "success"}
        if {"Ruvue Gate", "desktop", "reference / reference"} <= passed:
            return run, download(items[0])
    return None


def validate(files, state, source):
    meta = json.loads(files["manifest.json"])
    require(meta["revision"] == source["head_sha"] and meta["run"] == str(source["id"])
            and meta["attempt"] == str(source["run_attempt"]), "Wrong run")
    require(meta["files"] == {n: digest(b) for n, b in files.items() if n != "manifest.json"}, "Bad receipt")
    require(time.time() < meta["expires"] <= time.time() + 3 * 86400, "Expired evidence")
    matches = {k for k in ("desktop", "shell", "chrome") if meta["keys"][k] == state["keys"][k]}
    if "shell" in matches:
        require(digest(files["cli.bin"]) == json.loads(files["desktop.json"])["cli_sha256"], "Wrong CLI")
    if "desktop" in matches:
        require(source["head_sha"] == state["revision"] and matches == {"desktop", "shell", "chrome"},
                "Incomplete desktop key")
        from api_lite_report import verify_pair
        verify_pair(files["lite-behavior.json"], files["lite-behavior.log"])
        report, desktop, batch = [json.loads(files[n + ".json"]) for n in ("report", "desktop", "batch")]
        require("receipt" not in report and report["renderer"] == state["renderer"], "Chained or wrong renderer")
        require(digest(files["batch.json"]) == desktop["suite"]["batch"]["report_sha256"]
                and digest(files["prime.png"]) == batch["fontPrime"], "Wrong batch artifacts")
        visual_receipts(batch, read(ROOT / "tools/css-compat/native-goldens.json"))
        inventory = check(report, desktop, batch, read(BASE), state["revision"], "L3")
        require(inventory == json.loads(files["inventory.json"]), "Changed coverage")
    return matches


def restore(state, source, files):
    matches = validate(files, state, source)
    if "chrome" in matches:
        REF.mkdir(parents=True, exist_ok=True)
        for name, data in files.items():
            if re.fullmatch(r"[0-9a-f]{64}\.json", name):
                (REF / name).write_bytes(data)
    if "shell" in matches:
        CLI.parent.mkdir(parents=True, exist_ok=True)
        CLI.write_bytes(files["cli.bin"])
        if "desktop" not in matches:
            archive, = api(f"/actions/runs/{source['id']}/artifacts?name=offline-hosts-v2")["artifacts"]
            restore_pool(download(archive, 2 * 1024**3), json.loads(files["manifest.json"])["hosts"])
    if "desktop" in matches:
        desktop = json.loads(files["desktop.json"])
        directory = Path(desktop["suite"]["batch"]["directory"])
        require(directory.resolve().parent == (OUT / "css-batch").resolve(), "Different workspace")
        (directory / "font-prime").mkdir(parents=True, exist_ok=True)
        (directory / "font-prime/alphabet.png").write_bytes(files["prime.png"])
        (directory / "report.json").write_bytes(files["batch.json"])
        save(OUT / "css-seal/desktop.json", desktop)
        save(OUT / "css-gates/summary.json", desktop["suite"])
        for name in ("lite-behavior.json", "lite-behavior.log"):
            (OUT / name).write_bytes(files[name])
        (LOG / "source-l3.json").write_bytes(files["report.json"])
    if matches:
        state["expires"] = json.loads(files["manifest.json"])["expires"]
    state.update(matches=sorted(matches), source=source["html_url"], cli=digest(files["cli.bin"]))


def reuse_desktop(event, ref):
    # L3 push receipts do not contain the release-only extended copy counters.
    return event == "push" and ref.startswith("refs/heads/")


def prepare():
    start = time.monotonic()
    env = os.environ
    state = dict(matches=[], revision=env["GITHUB_SHA"], renderer=env["RUVUE_PIN"])
    token = env.pop("GH_TOKEN")
    try:
        state["keys"] = fingerprints()
        state["expires"] = int(time.time()) + 3 * 86400
        reuse = reuse_desktop(env["GITHUB_EVENT_NAME"], env.get("GITHUB_REF",""))
        if reuse or env["GITHUB_EVENT_NAME"] == "schedule":
            env["GH_TOKEN"] = token
            found = candidate()
            if found and reuse:
                restore(state, *found)
            elif found and "desktop" in validate(found[1], state, found[0]):
                save(LOG / "expected.json", snapshot(found[1]))
    except Exception as error:
        # Never log signed URLs. A cache miss cannot authorize reuse.
        state.update(matches=[], miss=type(error).__name__)
        print("::warning::Desktop receipt unavailable", state["miss"])
        CLI.unlink(missing_ok=True)
        for path in POOL.glob("*"):
            path.unlink()
        for path in REF.glob("*.json"):
            path.unlink()
    env.pop("GH_TOKEN", None)
    state["lookupSeconds"] = round(time.monotonic() - start, 3)
    save(STATE, state)
    print(json.dumps(state))


def snapshot(files):
    batch = json.loads(files["batch.json"])
    return dict(inventory=json.loads(files["inventory.json"]),
                cases={name: {k: data.get(k) for k in ("files", "pixels", "chrome", "scenario")}
                       for name, data in batch["inputs"].items()})


def restore_pool(files, expected):
    require(expected and set(files) == set(expected), "Missing offline hosts")
    for name, data in files.items():
        require((name == "icudtl.dat" or re.fullmatch(r"[0-9a-f]{32}\.(exe|json)", name))
                and digest(data) == expected[name], "Wrong offline host")
    POOL.mkdir(exist_ok=True)
    for name, data in files.items():
        (POOL / name).write_bytes(data)


def pooled(batch):
    for run in (batch, batch["generated"]):
        yield from run["hosts"]


def stage_hosts(hosts):
    BUILT.mkdir(exist_ok=True)
    for host in hosts:
        binary = Path(host["executable"])
        ident = host["cache"]["key"]
        require(re.fullmatch("[0-9a-f]{32}", ident), "Invalid pooled host")
        if host["cache"].get("verifiedPool"):
            index = read(POOL / (ident + ".json"))
        else:
            index = {n: digest((binary.parent / n).read_bytes())
                     for n in ("main.rs", "Cargo.toml", "Cargo.lock")}
            api = binary.with_name("ruvue_api.rs")
            if api.is_file():
                index["ruvue_api.rs"] = digest(api.read_bytes())
        data = binary.read_bytes()
        index["exe"] = digest(data)
        icu = binary.with_name("icudtl.dat").read_bytes()
        shared = BUILT / "icudtl.dat"
        require(icu and (not shared.exists() or shared.read_bytes() == icu), "Mixed ICU profiles in host pool")
        if not shared.exists():
            shared.write_bytes(icu)
        index["icudtl.dat"] = digest(icu)
        (BUILT / (ident + ".exe")).write_bytes(data)
        save(BUILT / (ident + ".json"), index)


def seal():
    state = read(STATE)
    report = read(LOG / "report.json")
    batch = read(LOG / "batch.json")
    parity = read(OUT / "css-parity/report.json") if "receipt" not in report else {}
    hits = sum(bool(x.get("reused")) for x in parity.get("references", {}).values())
    stats = dict(lookup=state["lookupSeconds"], matches=state["matches"], chromeHits=hits,
                 source=state.get("source"), seconds=report["seconds"], cases=len(batch["inputs"]),
                 hosts=sum(1 for _ in pooled(batch)),
                 buildSeconds={name: sum(h["buildUs"] for h in run["hosts"]) / 1e6
                               for name, run in (("preview", batch),
                                                 ("generated", batch["generated"]))},
                 rebuilt=sum(len(h["rebuilt"]) for h in pooled(batch)),
                 referenceSeconds=batch["referenceSeconds"], batchSeconds=batch["seconds"])
    stats["poolHits"] = sum(bool(h["cache"].get("verifiedPool")) for h in pooled(batch))
    if "receipt" in report:
        stats["originalL3Seconds"] = read(LOG / "source-l3.json")["seconds"]
    save(LOG / "fp-metrics.json", stats)
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf8") as out:
        print("Desktop fingerprint metrics", json.dumps(stats), file=out)
    if os.environ["GITHUB_EVENT_NAME"] == "schedule":
        producers = read(LOG / "cross-runner.json")["producers"]
        prior = any(u["prior"] for group in producers.values() for u in group["units"])
        require(not state["matches"] and not hits and not prior and "receipt" not in report,
                "Daily run must be cold")
    if report["level"] != "L3" or "receipt" in report or "keys" not in state:
        return
    desktop = read(OUT / "css-seal/desktop.json")
    prime = Path(desktop["suite"]["batch"]["directory"]) / "font-prime/alphabet.png"
    paths = [LOG / (n + ".json") for n in ("report", "inventory", "batch")]
    paths += [OUT / "css-seal/desktop.json", OUT / "lite-behavior.json", OUT / "lite-behavior.log", *REF.glob("*.json")]
    files = {p.name: p.read_bytes() for p in paths}
    files.update({"cli.bin": CLI.read_bytes(), "prime.png": prime.read_bytes()})
    if (LOG / "expected.json").exists():
        require(snapshot(files) == read(LOG / "expected.json"), "Cold inventory or pixel drift")
    hosts = {h["cache"]["key"] + ext for h in pooled(batch) for ext in (".exe", ".json")}
    if hosts:
        hosts.add("icudtl.dat")
    host_hashes = read(LOG / "hosts.json")
    require(hosts == set(host_hashes), "Incomplete offline host archive")
    save(PACK / "manifest.json", dict(revision=state["revision"], keys=state["keys"], expires=state["expires"],
         hosts=host_hashes,
         run=os.environ["GITHUB_RUN_ID"], attempt=os.environ["GITHUB_RUN_ATTEMPT"],
         files={name: digest(data) for name, data in files.items()}))
    for name, data in files.items():
        (PACK / name).write_bytes(data)


def probe():
    """Independent, disposable post-check. No production receipt is read or issued."""
    cli = OUT / "debug/ruvue.exe"
    browser = Path(os.environ["ProgramFiles"]) / "Google/Chrome/Application/chrome.exe"
    results = {}
    env = dict(os.environ, RUVUE_FP="1", RUVUE_VISUAL_PROFILE="windows-warp-v1")
    require(not POOL.exists() and not REF.exists(), "Probe requires a cold runner")
    for mode in ("cold", "warm", "invalid"):
        start = time.monotonic()
        subprocess.run([sys.executable, "tools/css-parity.py", "--cli", cli, "--case", "boxes"],
                       check=True, env=env)
        parity_time = time.monotonic() - start
        runs = sorted((REF.parent / "runs").glob("*/report.json"))
        parity = read(runs[-1])
        refs = parity["references"]
        hits = sum(bool(r.get("reused")) for r in refs.values())
        require(len(refs) == 16 and hits == {"cold": 0, "warm": 16, "invalid": 15}[mode],
                f"Unexpected Chrome hits {mode} {hits}")
        measurements = {}
        hosts = []
        start = time.monotonic()
        for kind, flags in (("preview", []), ("generated", ["--static-rust"])):
            receipt = LOG / (mode + "-" + kind + ".json")
            before = time.monotonic()
            subprocess.run([sys.executable, "tools/css-compat/batch/run.py", cli, "--browser", browser,
                            "--case", "orientation", "--receipt", receipt, *flags], check=True, env=env)
            measurements[kind] = time.monotonic() - before
            batch = read(Path(read(receipt)["directory"]) / "report.json")
            hosts.extend(batch["hosts"])
            frames = {k: [v["scenario"], v["pixels"], v["chrome"]] for k, v in batch["inputs"].items()}
            if kind == "preview":
                preview = frames
            else:
                require(preview == frames, "Preview and generated output drift")
        elapsed = time.monotonic() - start
        reused = sum(bool(h["cache"].get("verifiedPool")) for h in hosts)
        require(hosts and reused == {"cold": 0, "warm": len(hosts), "invalid": len(hosts)-1}[mode],
                f"Unexpected pooled hits {mode} {reused}")
        results[mode] = dict(parts=measurements, boxesSeconds=parity_time, batchSeconds=elapsed, chromeHits=hits,
                             poolHits=reused, hosts=len(hosts), scenarios=len(batch["inputs"]),
                             rebuilt=sum(len(h["rebuilt"]) for h in hosts))
        save(LOG / "component-probe.json", results)
        sample = [parity["cases"], {n: r["frames"] for n, r in refs.items()},
                  {k: [v["scenario"], v["pixels"], v["chrome"]] for k, v in batch["inputs"].items()}]
        if mode == "cold":
            expected = sample
            stage_hosts(hosts)
            files = {p.name: p.read_bytes() for p in BUILT.iterdir()}
            restore_pool(files, {name: digest(data) for name, data in files.items()})
        else:
            require(sample == expected, "Warm browser or host output drift")
        if mode == "warm":
            next(REF.glob("*.json")).write_bytes(b"{}")
            (POOL / (hosts[-1]["cache"]["key"] + ".json")).write_bytes(b"{}")
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf8") as out:
        print("Component replay and corruption probe", json.dumps(results), file=out)


def benchmark():
    """Same-run experiment, after the real gate. Never export the warm report as a receipt."""
    start = time.monotonic()
    env = os.environ
    ident = env["GITHUB_RUN_ID"]
    # Upload completion may precede REST visibility. Retry only the read of this
    # run's newly uploaded artifact. No failed check or digest is retried.
    for delay in (0, 2, 5, 10):
        time.sleep(delay)
        artifacts = api("/actions/runs/" + ident + "/artifacts?name=" + ARTIFACT)["artifacts"]
        if not artifacts:
            continue
        try:
            files = download(artifacts[0])
            break
        except urllib.error.HTTPError as error:
            if error.code != 404:
                raise
    else:
        raise RuntimeError("New receipt was not available from Actions")
    del env["GH_TOKEN"]
    source = dict(id=ident, head_sha=env["GITHUB_SHA"], run_attempt=env["GITHUB_RUN_ATTEMPT"],
                  html_url=env["GITHUB_SERVER_URL"] + "/" + env["GITHUB_REPOSITORY"] + "/actions/runs/" + ident)
    original = read(STATE)
    state = dict(original, keys=fingerprints())
    restore(state, source, files)
    require("desktop" in state["matches"], "Warm benchmark missed")
    warm = LOG / "warm.json"
    save(STATE, state)
    try:
        subprocess.run([sys.executable, "tools/verify.py", "--level", "L3", "--report", warm], check=True)
    finally:
        save(STATE, original)
    report = read(warm)
    actual = check(report, read(OUT / "css-seal/desktop.json"), read(LOG / "batch.json"),
                   read(BASE), state["revision"], "L3")
    require(actual == read(LOG / "inventory.json") and report.get("receipt") == source["html_url"],
            "Warm inventory drift")
    timing = dict(cold=read(LOG / "report.json")["seconds"], warm=round(time.monotonic()-start, 3),
                  stages=len(actual["stages"]), tests=len(actual["tests"]), cases=len(actual["cases"]))
    save(LOG / "comparison.json", timing)
    with open(env["GITHUB_STEP_SUMMARY"], "a", encoding="utf8") as summary:
        print("Same-run desktop L3 including warm download", json.dumps(timing), file=summary)


if __name__ == "__main__":
    {"prepare": prepare, "seal": seal, "benchmark": benchmark, "probe": probe}[sys.argv[1]]()
