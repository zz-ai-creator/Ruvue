"""Select GitHub jobs from the exact push range. Unknown changes keep full coverage."""
from datetime import datetime, timedelta, timezone
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from application_cases import run_case
from verify import affected, output

JOBS = ("markdown", "generated", "contracts", "editor", "affected", "portable", "projection", "desktop")
# docs/media is reserved for published illustrations and data, never test inputs.
MEDIA_SUFFIXES = {".svg", ".png", ".jpg", ".jpeg", ".webp", ".gif", ".avif",
                  ".webm", ".mp4", ".json", ".csv"}
EXAMPLES = {
    "dashboard": ("App", "test"),
    "rust-tasks": ("App", "test"),
    "counter": ("Counter", "smoke"),
    "bindings": ("Bindings", "smoke"),
    "hello-world": ("App", "smoke"),
    "events": ("Events", "smoke"),
    "layouts": ("LayoutDemo", "smoke"),
    "people": ("People", "smoke"),
    "locale-switch": ("App", "test"),
    "registry": ("RegistryDemo", "smoke"),
}
NATIVE_ONLY = {"dashboard", "rust-tasks", "locale-switch"}
MODULES = {
    "ruvue-css": "css", "ruvue-parser": "template", "ruvue-compiler": "template",
    "ruvue-runtime": "runtime", "ruvue-web": "web",
}


def full(reason, level="L3"):
    return dict(level=level, reasons=[reason], domains=[], packages=[], examples=[],
                jobs=["contracts", "editor", "portable", "projection", "desktop"])


def select(files, metadata=None):
    if not files:
        return full("No trustworthy changed paths")
    jobs, domains, examples, sources = set(), set(), set(), set()
    for path in sorted(files):
        if path.startswith("docs/reference/") or path in {
                "docs/guide/templates.md", "docs/guide/templates.zh-CN.md",
                "docs/script-api.md", "docs/script-api.zh-CN.md",
                "tools/docs.py", "tools/doc_query.py"}:
            jobs.add("generated")
        elif path.startswith("docs/media/") and Path(path).suffix.lower() in MEDIA_SUFFIXES:
            jobs.add("markdown")
        elif path.startswith("editors/vscode/"):
            jobs.add("markdown" if path.endswith(".md") else "editor")
        elif path in {"README.md", "README.zh-CN.md", "AGENTS.md"} or (
                path.startswith(("docs/", "examples/", "tools/")) and path.endswith(".md")):
            jobs.add("markdown")
        elif path in {"tools/wpt/" + name for name in (
                "Probe.rv", "GlobalsTS.rv", "Scopes.rv", "globals.json", "scopes.json",
                "globals.js", "image-data.js", "canvas-batch.js", "interaction.js", "manifest.json",
                "differences.json", "Commands.rv", "Pixels.rv")}:
            domains.add("web")
        elif path.startswith("types/") and path.endswith(".d.ts"):
            domains.add("web")
        elif match := re.fullmatch(r"crates/([^/]+)/(src|tests)/.+\.(rs|js|inc)", path):
            domain = MODULES.get(match[1])
            if not domain:
                return full("Shared protocol, host or unclassified Rust package")
            domains.add(domain)
            sources.add(path)
            if match[1] == "ruvue-compiler" and "/src/" in path:
                # Compiler output is shared by templates, CSS and event bindings.
                domains.update(("css", "web"))
        elif match := re.fullmatch(r"examples/([^/]+)/(.+)", path):
            name, item = match.groups()
            if name not in EXAMPLES:
                return full("Unmapped example or standalone Cargo application")
            stem, scenario = EXAMPLES[name]
            allowed = {stem + ".rv", scenario + ".json"}
            if name == "rust-tasks":
                allowed.add("Entry.rv")
            elif name not in NATIVE_ONLY:
                allowed.add("Rust.rv")
            if item not in allowed:
                return full("Unmapped fixture or example dependency")
            examples.add(name)
        else:
            return full("Shared, build, CI or unclassified input")
    packages = []
    if domains:
        jobs.update(("contracts", "editor", "affected", "portable", "projection"))
        if domains & {"runtime", "web"}:
            # Shared runtime includes the standalone V8 project outside Cargo's workspace.
            domains.add("web")
        else:
            if metadata is None:
                metadata = json.loads(output("cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"))
            packages = affected(metadata, sources, [], True)
            if not packages:
                return full("No safe reverse dependency closure")
    if examples:
        jobs.update(("affected", "generated"))
    if "contracts" in jobs:
        jobs.discard("generated")
    if jobs & {"generated", "contracts"}:
        jobs.discard("markdown")
    reasons = []
    if "markdown" in jobs:
        reasons.append("Static pages, links and documentation assets.")
    if "generated" in jobs:
        reasons.append("Generated reference or example source.")
    if "editor" in jobs:
        reasons.append("Editor inputs or framework contracts.")
    if domains:
        reasons.append("Rust and host coverage for " + ", ".join(sorted(domains)) + ".")
    if examples:
        reasons.append("Changed scenario or entry point.")
    return dict(level="L2" if "affected" in jobs else "focused",
                reasons=reasons, jobs=sorted(jobs),
                domains=sorted(domains), packages=packages, examples=sorted(examples))


def push_files(before, head, ref):
    if not all(re.fullmatch("[0-9a-f]{40}", sha) and sha != "0"*40 for sha in (before, head)):
        raise ValueError("Missing push boundary")
    if head != output("git", "rev-parse", "HEAD"):
        raise ValueError("Unexpected checkout")
    output("git", "merge-base", "--is-ancestor", before, head)
    bases = {before}
    if ref != "refs/heads/main":
        bases.add(output("git", "merge-base", "origin/main", head))
    files = set()
    for base in bases:
        # NUL framing retains unusual names. Both paths of every move must be classified.
        raw = output("git", "diff", "--no-renames", "--name-only", "-z", base, head, "--")
        files.update(filter(None, raw.split("\0")))
    return files


def plan(event, ref, before, head):
    if ref.startswith("refs/tags/v"):
        return full("Version tag", "L4")
    if event != "push" or not ref.startswith("refs/heads/") or ref.startswith("refs/heads/release/"):
        return full("Scheduled, manual, integration or release branch verification")
    try:
        return select(push_files(before, head, ref))
    except (OSError, ValueError, subprocess.CalledProcessError):
        return full("Unavailable diff, non-fast-forward push or missing dependency graph")


def verified_main(run, jobs, head, repo):
    if not (run.get("head_sha") == head and run.get("head_branch") == "main"
            and run.get("event") == "push" and run.get("status") == "completed"
            and run.get("conclusion") == "success"
            and run.get("path") == ".github/workflows/verification.yml"
            and (run.get("head_repository") or {}).get("full_name") == repo
            and run.get("run_attempt") == 1):
        return False
    required = {"scope", "reference / reference", "portable (ubuntu-latest)",
                "projection", "desktop", "Ruvue Gate"}
    for job in jobs:
        if job.get("name") in required:
            if (job.get("conclusion") != "success" or job.get("head_sha") != head
                    or job.get("run_id") != run["id"] or job.get("run_attempt") != 1):
                return False
            required.remove(job["name"])
    return not required


def main_receipt(head):
    # Only the trusted release push receives a token. API uncertainty costs
    # another full run, never a skipped check.
    repo = os.environ["GITHUB_REPOSITORY"]

    def api(path):
        return json.loads(subprocess.check_output(
            ["gh", "api", f"repos/{repo}/actions/{path}"], timeout=25))

    try:
        runs = api(f"workflows/verification.yml/runs?branch=main&event=push&head_sha={head}")
        for run in runs["workflow_runs"][:5]:
            if run["conclusion"] != "success":
                continue
            age = datetime.now(timezone.utc) - datetime.fromisoformat(run["created_at"])
            if not timedelta(0) <= age <= timedelta(hours=72):
                continue
            run_id = int(run["id"])
            jobs = api(f"runs/{run_id}/jobs?per_page=100")
            if jobs["total_count"] == len(jobs["jobs"]) and verified_main(run, jobs["jobs"], head, repo):
                return run_id
    except (OSError, ValueError, KeyError, TypeError, AttributeError, subprocess.SubprocessError) as error:
        print("Main evidence unavailable:", type(error).__name__)
    return None


def release_plan(event, ref, head, result):
    if (event == "push" and ref.startswith("refs/heads/release/")
            and result["level"] == "L3" and os.environ.get("GH_TOKEN")):
        receipt = main_receipt(head)
        if receipt:
            return dict(result, jobs=["markdown"], mainRun=receipt,
                        reasons=[f"Verified main L3 run {receipt} on {head}. Recheck documentation on the release branch."])
    return result


def portable_platforms(event, ref):
    if event in ("schedule", "workflow_dispatch") or ref.startswith("refs/tags/v"):
        return ["ubuntu-latest", "macos-15", "macos-latest"]
    return ["ubuntu-latest"]


def publish():
    env = os.environ
    before, head = env.get("BEFORE", ""), env["GITHUB_SHA"]
    result = plan(env["GITHUB_EVENT_NAME"], env["GITHUB_REF"], before, head)
    result = release_plan(env["GITHUB_EVENT_NAME"], env["GITHUB_REF"], head, result)
    result.update(before=before, head=head,
                  platforms=portable_platforms(env["GITHUB_EVENT_NAME"], env["GITHUB_REF"]))
    jobs = set(result["jobs"])
    if not jobs or jobs - set(JOBS):
        raise ValueError("Invalid verification plan")
    print(json.dumps(result, indent=2))
    with open(env["GITHUB_OUTPUT"], "a", encoding="utf8") as out:
        print("plan=" + json.dumps(result, separators=(",", ":")), file=out)
    with open(env["GITHUB_STEP_SUMMARY"], "a", encoding="utf8") as out:
        print(f"## {result['level']} · {head[:12]}\n", file=out)
        print(*result["reasons"], file=out)
        print("\nPush base:", before or "n/a", file=out)
        for key in ("domains", "packages", "examples"):
            if result[key]:
                print(f"\n{key}: " + ", ".join(result[key]), file=out)
        if "portable" in jobs:
            print("\nPlatforms: " + ", ".join(result["platforms"]), file=out)
        print("\nSelected: " + ", ".join(sorted(jobs)), file=out)
        print("\nSkipped (outside this scope or covered by a broader job): "
              + ", ".join(sorted(set(JOBS) - jobs)), file=out)
        print("\nContracts include generation and Markdown. Full desktop includes module tests.", file=out)


def run_affected(result):
    if result["head"] != output("git", "rev-parse", "HEAD") or result["level"] != "L2":
        raise ValueError("Wrong revision or scope")
    domains = result["domains"]
    if domains:
        args = [sys.executable, "tools/verify.py"]
        if result["packages"]:
            args += ["--level", "L2"]
            for package in result["packages"]:
                args.extend(["--package", package])
        else:
            args += ["--level", "Core", "--browser-only"]
        for domain in domains:
            args.extend(["--ci-domain", domain])
        subprocess.run(args, check=True)
    else:
        subprocess.run(["cargo", "build", "--locked", "-p", "ruvue-cli"], check=True)
    cli = Path("target/debug/ruvue.exe").resolve()
    for name in result["examples"]:
        stem, scenario = EXAMPLES[name]
        folder = Path("examples") / name
        native = name in NATIVE_ONLY
        for engine in (["native"] if native else ["native", "quickjs", "v8"]):
            entry = stem if native or engine != "native" else "Rust"
            steps = folder / (scenario + ".json")
            report = run_case(cli, folder / (entry + ".rv"), steps, engine)
            receipt = Path("target/verification") / f"{name}-{engine}.json"
            receipt.parent.mkdir(exist_ok=True, parents=True)
            receipt.write_text(json.dumps(report), encoding="utf8")


if __name__ == "__main__":
    if sys.argv[1:] == ["affected"]:
        run_affected(json.loads(os.environ["PLAN"]))
    elif not sys.argv[1:]:
        publish()
    else:
        raise SystemExit("Unexpected scope command")
