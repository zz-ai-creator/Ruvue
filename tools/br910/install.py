"""Prepare an isolated cache tool from a verified local zip. Never change PATH."""

import hashlib
import sys
import zipfile

from config import root, sc

digest = "7c206a459043cedd80071427ab405001db4dc839fef9eb39989f24246d3d201e"
if __name__ == "__main__":
    root.mkdir(exist_ok=True, parents=True)
    with open(sys.argv[1], "rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != digest:
            raise ValueError("sccache archive digest mismatch")
        with zipfile.ZipFile(stream) as z:
            (exe,) = [n for n in z.namelist() if n.endswith("/sccache.exe")]
            data = z.read(exe)
            if sc.exists():
                if sc.read_bytes() != data:
                    raise ValueError("Unexpected installed binary")
            else:
                with sc.open("xb") as dst:
                    dst.write(data)
