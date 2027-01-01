import hashlib

from lab import f

files = [f / "crates/rufluent/ruvue-generated/views.rs"] + [
    f / "examples" / app / "target/ruvue" / file
    for app in ("buttons", "badges")
    for file in ("dynamic.rs", "static.rs", "app.rvui")
]


def capture():
    data = {}
    for file in files:
        content = file.read_bytes()
        data[file.relative_to(f).as_posix()] = [
            hashlib.sha256(content).hexdigest(),
            len(content),
        ]
    return data
