import hashlib
import json
import re
import subprocess as sp
import sys
import time

from bench import HERE, LAB, write

sdk = next(
    (
        LAB
        / (sys.argv[1] if len(sys.argv) > 1 else "A6")
        / "build/debug/build/skia-bindings"
    ).glob("*/out/skia/skia-bindings.lib")
).parent
out = LAB / "native"
out.mkdir(exist_ok=True)
libs = list(sdk.glob("*.lib"))
inputs = {
    p.name: hashlib.sha256(p.read_bytes()).hexdigest()
    for p in libs + [sdk / "bindings.rs"]
}
expected = HERE / "skia-inputs.json"
if inputs != json.loads(expected.read_text()):
    raise ValueError("SDK inputs differ from BR06")
names = set()
t = time.perf_counter()
for lib in libs:
    txt = sp.check_output(["dumpbin", "/linkermember:1", lib]).decode(errors="replace")
    names.update(re.findall(r"^\s*[0-9A-F]+\s+(\S+)\s*$", txt, re.MULTILINE))
raw = (sdk / "bindings.rs").read_text()
want = set(re.findall(r'#\[link_name = "(?:\\u\{1\})?([^"]+)"\]', raw))
want.update(re.findall(r"pub fn (\w+)\(", raw))
exports = sorted(n for n in names & want if not n.startswith("__imp_"))
print("exports", len(exports))
write(out / "sk.def", "EXPORTS\n" + "\n".join("    " + n for n in exports) + "\n")
cmd = [
    "link.exe",
    "/dll",
    "/def:sk.def",
    "/out:br_skia.dll",
    "/opt:ref",
    "/opt:icf",
    *libs,
    *[
        l + ".lib"
        for l in [
            "usp10",
            "ole32",
            "user32",
            "gdi32",
            "fontsub",
            "advapi32",
            "kernel32",
            "oleaut32",
            "shell32",
            "uuid",
            "dwrite",
            "windowscodecs",
        ]
    ],
]
with open(out / "link.log", "wb") as f:
    sp.run(cmd, cwd=out, stdout=f, stderr=sp.STDOUT, check=True)
write(out / "native.time", str(time.perf_counter() - t))
