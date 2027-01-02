"""Publish only changed generated inputs. The caller holds the build-group lease."""
from pathlib import Path
import os
import tempfile
import hashlib
import stat

def stage(generate, source, ruvis, out):
    path = os.getenv("RU_METER_STAGE")
    if not path:
        generate(source, ruvis, out)
        return out
    work = Path(path)
    if work.parent != Path(os.environ["RUVUE_CACHE_DIR"]) or work.is_symlink() or work.resolve() != work.absolute():
        raise ValueError("unmanaged staging path")
    work.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=work.parent) as scratch:
        tmp = Path(scratch)/"input"
        generate(source, ruvis, tmp)
        names = {"Cargo.toml", "Cargo.lock", "initial.json", "next.json", "mode", "main.rs"}
        for f in work.iterdir():
            st = f.lstat()
            if (f.name not in names | {".lock-input"} or not stat.S_ISREG(st.st_mode)
                    or st.st_nlink != 1 or getattr(st, "st_file_attributes", 0) & 1024):
                raise ValueError(f"unsafe staged input {f}")
        if {f.name for f in tmp.iterdir()} != names:
            raise ValueError("unexpected meter inputs")
        # Cargo resolves the generated lock once. Invalidate it on either input change.
        digest = hashlib.sha256()
        for name in ("Cargo.toml", "Cargo.lock"):
            digest.update(hashlib.sha256((tmp/name).read_bytes()).digest())
        stamp = work/".lock-input"
        same = stamp.exists() and stamp.read_bytes() == digest.digest()
        for name in sorted(names):
            src, dest = tmp/name, work/name
            if dest.is_symlink() or not src.is_file():
                raise ValueError(name)
            if name == "Cargo.lock" and same and dest.is_file():
                continue
            if not dest.exists() or src.read_bytes() != dest.read_bytes():
                src.touch()
                src.replace(dest)
        if not same:
            pending = tmp/".lock-input"
            pending.write_bytes(digest.digest())
            pending.replace(stamp)
    out.mkdir(exist_ok=True,parents=True)
    return work


def digest_slot(folder):
    import json
    exe, = (folder/"meter").glob("*.exe")
    paths = [exe, folder/"meter/icudtl.dat"]
    if exe.name == "meter.exe":
        paths.extend(folder/f for f in ("cpu.log", "gpu.log", "pixels.json", "meter/meter.sha256"))
    return json.dumps({str(f.relative_to(folder)): hashlib.sha256(f.read_bytes()).hexdigest()
                       for f in paths}, sort_keys=True)


def publish(folder):
    tmp = folder/".pending"
    tmp.write_text(digest_slot(folder))
    tmp.replace(folder/".complete")


def lock_inputs(stack, *folders):
    for folder in folders:
        lease = folder/".lease"
        if not lease.exists():
            continue
        import msvcrt
        f = stack.enter_context(lease.open("r+b"))
        msvcrt.locking(f.fileno(), msvcrt.LK_NBLCK, 1)
        if (folder/".complete").read_text() != digest_slot(folder):
            raise ValueError(f"inconsistent slot {folder}")
