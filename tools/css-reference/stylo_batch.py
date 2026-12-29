"""Single-process NDJSON transport shared by the CLI comparisons and CSS gates."""
import json
from pathlib import Path
import subprocess


def batch(exe, requests):
    data = "".join(json.dumps(req, ensure_ascii=False) + "\n" for req in requests)
    process = subprocess.run([Path(exe).resolve()], input=data.encode(), capture_output=True, timeout=90)
    if process.returncode:
        reason = process.stderr.decode(errors="replace")[-800:]
        raise ValueError(f"{exe} exited with {process.returncode}: {reason}")
    replies = [json.loads(line) for line in process.stdout.splitlines()]
    if len(requests) != len(replies):
        raise ValueError("incomplete response")
    for reply in replies:
        if "error" in reply:
            raise ValueError(reply["error"])
    return replies
