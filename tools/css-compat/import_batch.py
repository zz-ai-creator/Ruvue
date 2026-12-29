"""Full checks with length-delimited Rust output. Keep one request in flight."""
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from threading import Timer


def versioned(data):
    return type(data.get("schemaVersion")) is int and data["schemaVersion"] == 1


def read_frame(stream, index, sources):
    header = json.loads(stream.readline())
    if (not versioned(header) or type(header.get("id")) is not int
            or header["id"] != index):
        raise ValueError("Mismatched full check response")
    size, digest, check = header["rustBytes"], header["rustSha256"], header["check"]
    if type(size) is not int or size < 0 or not versioned(check):
        raise ValueError("Invalid source frame")
    if check.get("ok") is False:
        if size or digest is not None:
            raise ValueError("Unexpected Rust on failed check")
        return check, b"", None
    if check.get("ok") is not True or check.get("checkMode") != "full" or "rust" in check:
        raise ValueError("Missing full check evidence")
    if size:
        code = stream.read(size)
        if len(code) != size:
            raise ValueError("Truncated Rust source")
    elif digest in sources:
        # Only this run's verified artifacts may supply a repeated body.
        code = sources[digest].read_bytes()
    else:
        raise ValueError("Unknown Rust source reference")
    if not code.endswith(b"\n") or hashlib.sha256(code).hexdigest() != digest:
        raise ValueError("Rust emission digest or terminator mismatch")
    return check, code, digest


@contextmanager
def deadline(worker):
    # Include pipe writes, reads and the final exit in the timeout.
    alarm = Timer(60, worker.kill)
    alarm.start()
    try:
        yield
    finally:
        alarm.cancel()
        alarm.join()


@contextmanager
def import_batch(cli):
    # stderr is a separate append-only trace, drained after each response.
    # A pipe could block on a warning-heavy sheet before the header arrives.
    with TemporaryDirectory() as tmp:
        log = Path(tmp) / "stderr"
        with log.open("wb") as sink, log.open("rb") as trace, subprocess.Popen(
                [cli, "check", "--emit-rust", "--batch", "--json"],
                env={**os.environ, "RUVUE_CSS_TRACE": "1"},
                stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=sink) as worker:
            count = 0
            sources = {}

            def request(directory):
                nonlocal count
                entry = str((directory / "App.rv").resolve(strict=True))
                data = json.dumps(dict(id=count, entry=entry))
                with deadline(worker):
                    worker.stdin.write((data + "\n").encode())
                    worker.stdin.flush()
                    check, code, digest = read_frame(worker.stdout, count, sources)
                count += 1
                if check["ok"]:
                    if check.get("entry") != entry:
                        raise ValueError("Unexpected full check entry")
                    # Match the independent command run in the case directory.
                    check["entry"] = "App.rv"
                    sources.setdefault(digest, directory / "emit.out")
                for issue in check["diagnostics"]:
                    if issue.get("file") == entry:
                        issue["file"] = "App.rv"
                        if issue.get("rendered", "").startswith(entry + ":"):
                            issue["rendered"] = "App.rv" + issue["rendered"][len(entry):]
                return check, code, trace.read()

            try:
                yield request
                with deadline(worker):
                    worker.stdin.close()
                    receipt = json.loads(worker.stdout.readline())
                    if (receipt != dict(schemaVersion=1, completed=count)
                            or not versioned(receipt) or type(receipt["completed"]) is not int):
                        raise ValueError("Incomplete full check batch")
                    if worker.stdout.read(1) or worker.wait(timeout=60) or trace.read():
                        raise RuntimeError("Unexpected output or error after full check batch")
            finally:
                if worker.poll() is None:
                    worker.kill()
                    worker.wait()
