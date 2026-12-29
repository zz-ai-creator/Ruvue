"""Consume the CLI diagnostic stream. A partial run cannot produce a passing gate."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import json
import subprocess


def outcome(data):
    if data.get("schemaVersion") != 1 or type(data.get("ok")) is not bool:
        raise ValueError("Invalid diagnostic response")
    issues = data["diagnostics"]
    if not isinstance(issues, list) or (not data["ok"] and not issues):
        raise ValueError("Missing diagnostic evidence")
    codes = {issue["code"] for issue in issues}
    if "RV0001" in codes:
        raise RuntimeError(issues)
    return ("rejected" if not data["ok"] else "warning" if issues else "accepted",
            "|".join(sorted(codes)))


@contextmanager
def contexts(cli, serial=False):
    if serial:
        def single(path):
            result = subprocess.run([cli, "context", path, "--json"], capture_output=True, timeout=60)
            reply = json.loads(result.stdout)
            if result.returncode != int(not reply["ok"]):
                raise RuntimeError(result.stderr)
            return reply

        yield single
        return

    # One request is outstanding. The caller may safely rewrite the same file
    # once its reply arrives. Keep the original 60 s timeout on every probe.
    with ThreadPoolExecutor(max_workers=1) as reader, subprocess.Popen(
            [cli, "context", "--batch", "--json"],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE) as worker:
        count = 0

        def receive():
            line = reader.submit(worker.stdout.readline).result(timeout=60)
            if not line:
                raise RuntimeError("Diagnostic batch ended without a complete response")
            return json.loads(line)

        def request(path):
            nonlocal count
            data = json.dumps(dict(id=count, entry=str(path)))
            worker.stdin.write((data + "\n").encode())
            worker.stdin.flush()
            reply = receive()
            if reply.get("id") != count or reply.get("schemaVersion") != 1:
                raise ValueError("Mismatched batch diagnostic")
            count += 1
            return reply

        try:
            yield request
            worker.stdin.close()
            if receive() != dict(schemaVersion=1, completed=count):
                raise ValueError("Incomplete diagnostic batch")
            if reader.submit(worker.stdout.readline).result(timeout=60) or worker.wait(timeout=60):
                raise RuntimeError("Unexpected output or error from diagnostic batch")
        finally:
            if worker.poll() is None:
                worker.kill()
                worker.wait()
