"""Advisory, syntax-only checks. Never reuse compiler, rendering or browser verdicts."""
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import NamedTemporaryFile
import time

# Reuse the standalone tool's transport, including its reply-count checks.
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "css-reference"))
try:
    from stylo_batch import batch
finally:
    sys.path.pop(0)

VERSION = 1


def options(parser):
    parser.add_argument("--stylo", type=Path, help="CSS reference executable for advisory syntax checks")
    parser.add_argument("--stylo-cache", type=Path, help="directory for validated Stylo parse results")


def digest(data):
    return sha256(data).hexdigest()


def encode(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=True).encode()


def atomic_write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    with NamedTemporaryFile(dir=path.parent, delete=False) as stream:
        temp = Path(stream.name)
        stream.write(data)
    try:
        temp.replace(path)
    finally:
        temp.unlink(missing_ok=True)


def normalized(reply):
    if not isinstance(reply, dict) or "error" in reply or reply.get("observations"):
        raise ValueError("Expected a Stylo parse result")
    for field in ("imports", "rules"):
        if type(reply.get(field)) is not int or reply[field] < 0:
            raise ValueError("Invalid Stylo rule count")
    if not isinstance(reply.get("diagnostics"), list):
        raise ValueError("Missing Stylo diagnostics")
    for issue in reply["diagnostics"]:
        if (not isinstance(issue, dict) or not isinstance(issue.get("message"), str)
                or any(type(issue.get(k)) is not int or issue[k] < 1 for k in ("line", "column"))):
            raise ValueError("Invalid Stylo diagnostic")
    return {field: reply[field] for field in ("imports", "rules", "diagnostics")}


def load(path, tool):
    try:
        state = json.loads(path.read_bytes())
        if state["version"] == VERSION and state["tool"] == tool and isinstance(state["items"], dict):
            return state["items"]
    except (FileNotFoundError, KeyError, ValueError, TypeError):
        pass
    return {}


def preflight(exe, cache_dir, group, sheets, report):
    start = time.monotonic()
    exe = exe.resolve(strict=True)
    tool = digest(exe.read_bytes())
    directory = cache_dir or Path(__file__).resolve().parents[2] / "target/css-stylo"
    cache = directory / (group + ".json")
    previous = load(cache, tool)
    # Keep the cache bounded to the current corpus. Keys cover the raw stylesheet,
    # executable, and protocol. Imports are parsed as syntax only, never fetched.
    sources = {}
    names = []
    for name, css in sheets:
        key = digest(css.encode())
        sources[key] = css
        names.append((name, key))
    current = {}
    missing = []

    def record(key, value):
        result = normalized(value)
        checksum = digest(encode([VERSION, tool, key, result]))
        return dict(result=result, sha256=checksum)

    for key in sources:
        try:
            entry = previous[key]
            if record(key, entry["result"]) == entry:
                current[key] = entry
                continue
        except (KeyError, TypeError, ValueError):
            pass
        missing.append(key)
    if missing:
        replies = batch(exe, [dict(css=sources[k]) for k in missing])
        for key, reply in zip(missing, replies, strict=True):
            current[key] = record(key, reply)
    if digest(exe.read_bytes()) != tool:
        raise RuntimeError("Stylo executable changed during preflight")
    if missing or len(previous) != len(current):
        atomic_write(cache, encode(dict(version=VERSION, tool=tool, items=current)))
    results = [dict(name=name, cssSha256=key, **current[key]["result"]) for name, key in names]
    summary = dict(group=group, sheets=len(names), unique=len(sources),
                   hits=len(current) - len(missing), parsed=len(missing),
                   issues=sum(len(r["diagnostics"]) for r in results),
                   seconds=time.monotonic() - start)
    atomic_write(report, encode(dict(version=VERSION, tool=tool, advisory=True,
                                     summary=summary, results=results)))
    print("Stylo preflight", json.dumps(summary), flush=True)
    return summary
