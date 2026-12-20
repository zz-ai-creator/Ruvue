"""Group CSS gate warnings by the first capability to investigate.

This is a triage index, not a claim that fixing a single capability resolves a
compound selector. Preserve every diagnostic, even for identical library files.
"""
from collections import Counter, defaultdict
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

from audit_warnings import branch


def capability(group, sample):
    text = sample.lower()
    if group.startswith("parse/@media"):
        if "forced-colors" in text:
            return "environment/forced-colors"
        if re.search(r"\b(?:hover|pointer)\s*:", text):
            return "environment/input-device"
    if group.startswith("selector/"):
        for pattern, key in (
            (r":popover-open\b", "popover-state"),
            (r":(?:user-)?(?:in)?valid\b|:-moz-ui-invalid\b", "constraint-validation"),
            (r":host\b|::part\b", "shadow-tree"),
            (r"::(?:file-selector-button|-webkit-file-upload-button)\b", "file-control"),
            (r"::(?:details-content|-webkit-details-marker)\b", "disclosure-parts"),
            (r"::(?:-moz-)?selection\b", "selection-paint"),
            (r"::backdrop\b", "top-layer"),
            (r"::(?:marker|-moz-list-bullet)\b", "list-marker"),
            (r"::(?:picker(?:-icon)?|-ms-expand)\b", "select-parts"),
            (r"::-(?:webkit-slider|moz-range|ms-(?:track|thumb))", "range-parts"),
            (r"::-(?:webkit-progress|moz-progress|ms-fill)", "progress-parts"),
            (r"::-webkit-(?:date|calendar)", "date-control"),
            (r"::-(?:webkit|moz)-color-swatch", "color-control"),
            (r"::-webkit-scrollbar\b", "scrollbar"),
            (r"::-webkit-(?:inner|outer)-spin-button", "number-control"),
            (r"::-webkit-search-(?:decoration|cancel-button)", "search-control"),
            (r"::-ms-check\b", "check-control"),
            (r":(?:-moz-focus(?:-inner|-outer|ring)|-o-prefocus)\b", "vendor-focus"),
            (r":(?:-moz-placeholder|-ms-input-placeholder)\b", "legacy-hint-state"),
            (r":-webkit-autofill\b", "autofill"),
            (r":open\b", "open-state"),
            (r":(?:visited|target)\b", "navigation-state"),
            (r":has\([^{}]*\[aria-", "relative-aria"),
            (r":is\([^{}]*&[^{}]*\):has\(", "nested-subject-list"),
            (r":not\([^)]*:(?:first|last|nth)-child", "negated-compound-rank"),
        ):
            if re.search(pattern, text):
                return "selector/" + key
        return "review/" + group
    if text.startswith("empty computed value for "):
        return "value/empty-substitution"
    if group.startswith("style/"):
        match = re.match(r"unsupported ruvis css declaration on [^:]+: ([-\w]+): (.*)", text)
        if match:
            name, value = match.groups()
            name = re.sub(r"^-(?:webkit|moz|ms|o)-", "", name)
            if name in ("overflow-wrap", "word-wrap"):
                return "style/word-breaking"
            if name in ("font-smoothing", "osx-font-smoothing"):
                return "style/font-smoothing"
            if name in ("font-family", "height", "background-color", "border-radius") and "var(" in value:
                return "review/computed-" + name
            return "style/" + name
    return group


def inventory(folder):
    cases = json.loads((folder / "warning-detail.json").read_bytes())
    counts = {r["case"] for r in json.loads((folder / "summary.json").read_bytes())}
    if set(cases) != counts:
        raise ValueError("Mismatch between case IDs")
    expected = json.loads((folder / "warning-groups.json").read_bytes())
    observed = defaultdict(Counter)
    buckets = defaultdict(lambda: defaultdict(Counter))
    sources = {}
    for case, row in cases.items():
        sheet = (folder / case / "library.css").read_bytes()
        if sha256(sheet).hexdigest() != row["sha256"]:
            raise ValueError(f"CSS audit input differs for {case}")
        sources[case] = dict(file=row["file"], sha256=row["sha256"])
        for group, stage, offset, sample in row["events"]:
            if not 0 <= offset < len(sheet):
                raise ValueError(f"Invalid source offset for {case}")
            if stage != "backend":
                # Decode at a byte boundary. Read beyond the original 120-character
                # sample, including later branches of a media query list.
                full = branch(sheet[offset:].decode().lstrip(), keep_list=group.startswith("parse/@media"))
                if not full.startswith(sample):
                    raise ValueError(f"Unmatched trace at {case}:{offset}")
                sample = full
            observed[group][case] += 1
            key = capability(group, sample)
            buckets[key][sample][case, offset, stage, group] += 1
    if observed != expected:
        raise ValueError("Mismatch between expanded events and historical diagnostics")
    results = []
    for key, fragments in sorted(buckets.items()):
        cases_seen = Counter()
        evidence = []
        for sample, locations in sorted(fragments.items()):
            for (case, *_), n in locations.items():
                cases_seen[case] += n
            evidence.append(dict(sample=sample, locations=[
                dict(case=c, byte=b, stage=s, diagnostic=g, count=n)
                for (c, b, s, g), n in sorted(locations.items())
            ]))
        results.append(dict(capability=key, events=sum(cases_seen.values()),
                            cases=dict(cases_seen), fragments=evidence))
    results.sort(key=lambda r: -r["events"])
    return dict(sources=sources, events=sum(r["events"] for r in results), groups=results)


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    report = inventory(folder)
    (folder / "capabilities.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf8")
    print(report["events"], "events", len(report["groups"]), "triage groups")
    print("events cases primary-tailwind primary-daisyui capability")
    for row in report["groups"]:
        cases = row["cases"]
        print(row["events"], len(cases), cases.get("5", 0), cases.get("6", 0), row["capability"])
