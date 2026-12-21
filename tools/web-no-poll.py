"""Reject fixed polling primitives in production hosts, including emitted Rust."""
import re
from pathlib import Path

root = Path(__file__).resolve().parents[1]
sources = [root / "apps/cli/src", *(root / "crates").glob("*/src")]
# Reviewed one-shot deadlines, remaining budgets and explicit caller waits.
one_shots = {
    ("ruvis_preview.inc", "recv_timeout(remaining)"),
    ("worker.rs", "recv_timeout(limit)"),
    ("worker.rs", "recv_timeout(limit.saturating_sub(start.elapsed()))"),
    ("tasks.rs", "wait_timeout(r, remaining)"),
    ("native.rs", "recv_timeout(wait.unwrap())"),
    ("network.rs", "timeout(DEADLINE)"),
    ("network.rs", "timeout(DEADLINE, fetch("),
    ("transport.rs", "recv_timeout(deadline.saturating_duration_since(Instant::now()))"),
    ("script.inc", "recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))"),
    ("ruvis_probe.inc", "sleep(Duration::from_secs(1))"),
    ("ruvis_timeline.inc", "sleep(std::time::Duration::from_secs(1))"),
    ("images.inc", "recv_timeout(std::time::Duration::from_secs(15))"),
    ("worker.rs", "recv_timeout(Duration::from_secs(2))"),
    ("lib.rs", "recv_timeout(std::time::Duration::from_millis(200))"),
}
pattern = re.compile(r"\b(?:park_timeout|sleep|try_wait|interval|yield_now|spin_loop|recv_timeout|timeout|wait_timeout)\s*\(")
script_pattern = re.compile(r"\b(?:setInterval|setTimeout)\s*\(")


def drain_deadline(text, offset):
    # All notifications share one shutdown budget. Never restart it on timeout.
    before = text[:offset].rsplit("\n}", 1)[-1]
    after = text[offset:].split("\n}", 1)[0]
    start = before.rfind("let start = std::time::Instant::now();")
    return (text.count("recv_timeout(") == 1
            and "pub fn scoped<T>(" in before
            and before.rfind("loop {") > start > before.rfind("drop(reset);") >= 0
            and after.startswith("recv_timeout(budget.saturating_sub(start.elapsed()))")
            and re.search(r"Err\(mpsc::RecvTimeoutError::Timeout\) => \{\s*errors\.push\([^\n]+;\s*break;\s*\}", after))


def watch_burst(text, offset):
    # Only a blocking notification may start this bounded drain.
    before = "".join(text[:offset].split())
    after = "".join(text[offset:].split())
    return (text.count("recv_timeout(") == 1
            and before.endswith("if!self.rescan{events.recv()?;"
                                "letend=Instant::now()+Duration::from_millis(12);"
                                "whileletSome(left)=end.checked_duration_since(Instant::now()){ifevents.")
            and after.startswith("recv_timeout(left.min(Duration::from_millis(2))).is_err(){break;}}}Ok(())}"))


errors = []
for folder in sources:
    for file in folder.rglob("*"):
        if file.suffix not in {".rs", ".inc", ".js"} or file.name=="tests.rs":
            continue
        text = file.read_text(encoding="utf8")
        for hit in (script_pattern if file.suffix==".js" else pattern).finditer(text):
            if file == root / "apps/cli/src/ruvis/inputs.rs" and watch_burst(text, hit.start()):
                continue
            if file.name=="ruvis.rs" and text.startswith("recv_timeout(Duration::from_secs(3).saturating_sub(sent.elapsed()))",hit.start()):
                continue
            if file == root / "crates/ruvue-runtime/src/teardown.rs" and drain_deadline(text, hit.start()):
                continue
            if (file.name == "worker.rs" and text.startswith("recv_timeout(Duration::from_secs(5))",hit.start())
                    and text[:hit.start()].rsplit("\n}", 1)[-1].startswith(
                        "\n\n#[cfg(test)]\n#[test]\nfn shutdown_with_a_full_request_slot_cannot_acknowledge_clean_teardown() {")):
                # Bound the two test rendezvous even if the worker fails to signal.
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
