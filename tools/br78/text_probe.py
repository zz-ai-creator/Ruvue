import json

from capture import capture
from lab import env, here
from series import cases, run, snapshot

if __name__ == "__main__":
    env()
    path = cases["button"][0]
    data = path.read_bytes()
    needle = b'class="caption"><slot/>'
    assert data.count(needle) == 1
    s = snapshot()
    results = [capture()]
    try:
        for n in range(1, 4):
            path.write_bytes(
                data.replace(needle, f'class="caption">Probe{n}<slot/>'.encode())
            )
            s = run("text", n, s)
            results.append(capture())
    finally:
        path.write_bytes(data)
    run("text", -1, s)
    results.append(capture())
    (here / "text.json").write_text(json.dumps(results, indent=1) + "\n")
    k = "examples/buttons/target/ruvue/app.rvui"
    assert len({d[k][0] for d in results}) == 4
    assert results[0] == results[-1]
