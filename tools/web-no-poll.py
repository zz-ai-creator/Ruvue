"""Reject fixed polling primitives in production hosts, including emitted Rust."""
import re
from pathlib import Path

root = Path(__file__).resolve().parents[1]
sources = [root / "apps/cli/src", *(root / "crates").glob("*/src")]
# One-shot benchmark phase boundaries and the V8 revision watchdog.
one_shots = {
    ("ruvis_probe.inc", "sleep(Duration::from_secs(1))"),
    ("ruvis_timeline.inc", "sleep(std::time::Duration::from_secs(1))"),
    ("images.inc", "recv_timeout(std::time::Duration::from_secs(15))"),
    ("worker.rs", "recv_timeout(Duration::from_secs(2))"),
    ("lib.rs", "recv_timeout(std::time::Duration::from_millis(200))"),
}
pattern = re.compile(r"\b(?:park_timeout|sleep|try_wait|interval)\s*\(|\b(?:recv_timeout|timeout|wait_timeout)\(\s*(?:std::time::)?Duration::from_(?:nanos|micros|millis|secs)\(")
script_pattern = re.compile(r"\bsetInterval\s*\(|\bsetTimeout\s*\([^;]*?,\s*\d+\s*\)")
errors = []
for folder in sources:
    for file in folder.rglob("*"):
        if file.suffix not in {".rs", ".inc", ".js"} or file.name=="tests.rs":
            continue
        text = file.read_text(encoding="utf8")
        for hit in (script_pattern if file.suffix==".js" else pattern).finditer(text):
            if file.name=="ruvis.rs" and text.startswith("recv_timeout(Duration::from_secs(3).saturating_sub(sent.elapsed()))",hit.start()):
                continue
            if file.name in {"native.rs","transport.rs"} and "#[cfg(test)]\nmod tests {" in text[:hit.start()]:
                # These three synchronization points are limited to the teardown tests.
                if text.startswith(("recv_timeout(Duration::from_secs(2))","recv_timeout(Duration::from_secs(1))","sleep(\n                    deadline.saturating_duration_since"),hit.start()):
                    continue
            if any(file.name == name and text.startswith(call,hit.start()) and
                   (name!="lib.rs" or "ruvue-v8" in file.parts) for name,call in one_shots):
                continue
            errors.append(f"{file.relative_to(root)}:{text.count(chr(10),0,hit.start())+1} {hit.group()}")
if errors:
    raise SystemExit("\n".join(errors))
print("Production polling guard passed")
