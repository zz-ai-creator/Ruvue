"""Expand one compiler summary per file, retaining source locations and case IDs."""
from collections import Counter, defaultdict
from hashlib import sha256
import json
from pathlib import Path
import re
import sys


def branch(text, *, keep_list=False):
    depth = 0
    quote = None
    escaped = False
    for i, char in enumerate(text):
        if escaped:
            escaped = False
        elif char == "\\":
            escaped = True
        elif quote:
            if char == quote:
                quote = None
        elif char in "'\"":
            quote = char
        elif char in "([":
            depth += 1
        elif char in ")]":
            depth -= 1
        elif not depth and (char in "{};" or (char == "," and not keep_list)):
            return text[:i].strip()
    return text.strip()


def syntax(stage, text):
    if stage == "animation":
        return "parse/animation-reference"
    head = branch(text.lstrip())
    if head.startswith("@media"):
        for feature in ("prefers-reduced-motion", "forced-colors", "prefers-color-scheme", "hover", "pointer", "width", "print"):
            if feature in head.lower():
                return "parse/@media-" + feature
    if head.startswith("@supports") and "color-mix(" in head:
        return "parse/@supports-color-mix"
    if head.startswith("@"):
        return "parse/" + re.split(r"[\s({]", head)[0].lower()
    if stage == "declaration":
        return "parse/declaration-or-nested-rule"
    if stage == "rule":
        return "parse/rule"
    if head == "&":
        return "selector/nesting-only"
    for pattern, cause in [
        (r"::|:(?:before|after)\b", "pseudo-element"),
        (r":has\(", "relational"),
        (r":(?:is|where|not)\(", "logical"),
        (r"~(?!=)|(?<![nN])\+", "sibling"),
        (r"\[", "attribute"),
        (r"(?<!\\):", "pseudo-class"),
        (r"^&(?:\s|>)", "nested-combinator"),
        (r"^&", "nested-compound"),
        (r"\*", "universal"),
    ]:
        if re.search(pattern, head, re.I):
            return "selector/" + cause
    return "selector/other"


def backend(message):
    if message == "Unsupported vertical-align: top":
        return "style/vertical-align"
    if message == "Text backgrounds require a rectangular, clipped text box":
        return "style/text-box"
    if message == "Expected a keyframes name in the same style scope":
        return "value/animation-reference"
    if message.startswith(("Unknown or cyclic", "Empty computed value for ")):
        return "value/variable-or-expression"
    if message.startswith("Expected a solid outline"):
        return "style/outline"
    match = re.match(r"Unsupported Ruvis CSS declaration on (\S+): ([^:]+): (.*)", message)
    if not match:
        raise ValueError(message)
    tag, key, value = match.groups()
    if value.lower() in ("inherit", "unset") and key in ("font-feature-settings","font-variation-settings","letter-spacing"):
        return "style/font-features-or-spacing"
    if value.lower() in ("inherit", "unset", "currentcolor"):
        return "style/" + value.lower()
    if key.startswith(("-moz-", "-webkit-", "-ms-")):
        return "style/vendor"
    if tag == "text" and key.startswith(("border", "background")):
        return "style/text-box"
    for prefix in ("font", "border", "outline", "background", "transition", "animation"):
        if key.startswith(prefix):
            return "style/" + prefix
    return "style/" + key


def shared_trace(path):
    """One parse has one stderr trace. Cross-check it against the structured check."""
    if any((path / name).exists() for name in ("check.log", "emit.log")):
        raise ValueError(f"Mixed import traces in {path}")
    log = (path / "compile.log").read_bytes()
    check = json.loads((path / "check.out").read_bytes())
    if check.get("ok") is not True or check.get("checkMode") != "full":
        raise ValueError(f"Missing full check in {path}")
    structured = Counter(
        f"warning: {d['file']}:{d['byte']}: {d['message']}"
        for d in check["diagnostics"] if d["code"] == "RV9102" and d["severity"] == "warning"
    )
    observed = Counter(line for line in log.decode().splitlines() if line.startswith("warning:"))
    if structured != observed:
        raise ValueError(f"CSS trace and JSON diagnostics disagree in {path}")
    return log


def audit(folder, legacy=False):
    rows = json.loads((folder / "summary.json").read_bytes())
    cases = defaultdict(dict)
    detail = {}
    for row in rows:
        case = row["case"]
        path = folder / case
        css = (path / "library.css").read_bytes()
        if (path / "compile.log").is_file():
            log = shared_trace(path)
        else:
            log = (path / "emit.log").read_bytes()
            assert log == (path / "check.log").read_bytes(), case
        events = []
        warnings = 0
        expected = [0, 0]
        observed = [0, 0]
        for line in log.decode().splitlines():
            if line.startswith("css-recovery "):
                _, stage, pos = line.split()
                offset = int(pos)
                observed[int(stage in ("declaration", "animation"))] += 1
                text = css[offset:offset+512].decode(errors="replace")
                cause = syntax(stage, text)
                sample = branch(text.lstrip())[:120]
            elif line.startswith("warning:"):
                warnings += 1
                pos, message = line.split("library.css:", 1)[1].split(": ", 1)
                offset = int(pos)
                summary = re.match(r"CSS recovery skipped (\d+) rules/selector branches and (\d+) declarations", message)
                if summary:
                    expected = list(map(int, summary.groups()))
                    continue
                if legacy:
                    # Old single-component runs used virtual App.rv + separator + CSS.
                    offset -= len((path / "App.rv").read_bytes()) + 1
                stage = "backend"
                sample = message.removeprefix("skipped declaration: ")
                cause = backend(sample)
            else:
                continue
            assert 0 <= offset <= len(css), (case, offset)
            events.append([cause, stage, offset, sample])
        assert warnings == row["warnings"] and expected == observed, (case, expected, observed)
        for cause, count in Counter(event[0] for event in events).items():
            cases[cause][case] = count
        detail[case] = dict(file=row["file"], sha256=sha256(css).hexdigest(), events=events)
    (folder / "warning-detail.json").write_text(json.dumps(detail, indent=2), encoding="utf8")
    return dict(sorted(cases.items(), key=lambda item: (-len(item[1]), item[0])))


def report(directory, legacy=False):
    groups = audit(directory, legacy)
    (directory / "warning-groups.json").write_text(json.dumps(groups, indent=2)+"\n", encoding="utf8")
    return groups


def media_conditions(folder):
    """Recover entire query lists behind the historical first-branch labels."""
    cases = json.loads((folder / "warning-detail.json").read_bytes())
    queries = defaultdict(list)
    for case, row in cases.items():
        events = [event for event in row["events"] if event[0].startswith("parse/@media")]
        if not events:
            continue
        sheet = (folder / case / "library.css").read_bytes()
        if sha256(sheet).hexdigest() != row["sha256"]:
            raise ValueError(f"CSS audit input differs for {case}")
        for group, stage, offset, _ in events:
            prelude = branch(sheet[offset:].decode("utf8").lstrip(), keep_list=True)
            queries[prelude].append([case, offset, stage, group])
    return [dict(query=query, count=len(locations), locations=locations)
            for query, locations in sorted(queries.items(), key=lambda item: (-len(item[1]), item[0]))]


def compare(baseline, current):
    """Compare identical inputs without letting removals cancel new diagnostics."""
    old, new = [json.loads((folder / "warning-detail.json").read_bytes())
                for folder in (baseline, current)]
    if old.keys() != new.keys():
        raise ValueError("CSS audit case IDs differ")
    changes = {}
    samples = defaultdict(list)
    for case, row in new.items():
        before = old[case]
        if any(before[k] != row[k] for k in ("file", "sha256")):
            raise ValueError(f"CSS audit input differs for {case}")
        apps = [(folder / case / "App.rv").read_bytes() for folder in (baseline, current)]
        if apps[0] != apps[1]:
            raise ValueError(f"CSS audit template differs for {case}")
        left, right = [Counter(map(tuple, data["events"])) for data in (before, row)]
        for direction, delta in (("added", right - left), ("removed", left - right)):
            for (group, stage, offset, sample), count in delta.items():
                samples[direction, group, stage, sample].append([case, offset, count])
    for direction in ("added", "removed"):
        rows = [dict(group=g, stage=s, sample=t, locations=locations,
                     count=sum(item[2] for item in locations))
                for (kind, g, s, t), locations in samples.items() if kind == direction]
        changes[direction] = sorted(rows, key=lambda r: (-r["count"], r["group"], r["sample"]))
    return changes


if __name__ == "__main__":
    if sys.argv[1:2] == ["--media"]:
        if len(sys.argv) != 3:
            raise SystemExit("usage: audit_warnings.py --media DIRECTORY")
        print(json.dumps(media_conditions(Path(sys.argv[2])), indent=2))
        raise SystemExit(0)
    if sys.argv[1:2] == ["--compare"]:
        if len(sys.argv) != 4:
            raise SystemExit("usage: audit_warnings.py --compare BASELINE CURRENT")
        print(json.dumps(compare(Path(sys.argv[2]), Path(sys.argv[3])), indent=2))
        raise SystemExit(0)
    directory = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent / "results"
    groups = report(directory, "--legacy" in sys.argv)
    print(len(set().union(*groups.values())), "warning cases")
    for cause, counts in groups.items():
        print(cause, len(counts), sum(counts.values()), *(counts.get(k, 0) for k in ("5","11","6")))
