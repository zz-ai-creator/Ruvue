"""Validate every rendered tile outside the timing interval and archive RGB as PNG."""
import hashlib
import struct
import zlib

from fixture import COLS, HEAD, TILE_H, TILE_W, height, shade

ACTIONS = ("mount", "one", "batch", "tone")


def png(rgb, width, height):
    def chunk(tag, body):
        return (struct.pack(">I", len(body)) + tag + body
                + struct.pack(">I", zlib.crc32(tag + body)))
    stride = width * 3
    data = b"".join(b"\0" + rgb[y:y + stride] for y in range(0, len(rgb), stride))
    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(data, 2)) + chunk(b"IEND", b""))


def tile(rgb, i):
    row, col = divmod(i, COLS)
    stride = COLS * TILE_W * 3
    pos = (HEAD + row * TILE_H) * stride + col * TILE_W * 3
    return b"".join(rgb[y:y + TILE_W * 3] for y in range(pos, pos + stride * TILE_H, stride))


def check_tiles(frames, cells):
    for i in range(cells):
        base, one, batch, tone = (tile(frames[action], i) for action in ACTIONS)
        if one != (batch if i == 0 else base) or len({base, batch, tone}) != 3:
            raise ValueError(f"unexpected pixel changes in tile {i}")


def check_styles(frames, cells):
    # 1px margin + centered 16px spark area inside a 22px tile. Check
    # the centerline, avoiding rounded corners and anti-aliased edges.
    stride = COLS * TILE_W * 3
    for i in range(cells):
        row, col = divmod(i, COLS)
        offset = (HEAD + row * TILE_H) * stride + col * TILE_W * 3
        color = bytes.fromhex(shade(i)[1:])
        for action, data in frames.items():
            bg = bytes.fromhex("365581" if action == "tone" else "192B48")
            corner = offset + 4 * stride + 4 * 3
            if data[corner:corner + 3] != bg:
                raise ValueError(f"wrong background for {action}, tile {i}")
            for j in range(4):
                bottom = offset + 19 * stride + (21 + j * 5) * 3
                top = bottom - (height(i, j) - 1) * stride
                if (data[top:top + 3] != color or data[bottom:bottom + 3] != color
                        or data[top - stride:top - stride + 3] != bg):
                    raise ValueError(f"wrong bar height or color for {action}, tile {i}, bar {j}")


def snapshots(folder, meta):
    frames = {a: (folder / f"{a}.rgb").read_bytes() for a in ACTIONS}
    w, h = meta["width"], meta["height"]
    if any(len(data) != w * h * 3 for data in frames.values()):
        raise ValueError("unexpected surface dimensions")
    check_tiles(frames, meta["cells"])
    check_styles(frames, meta["cells"])
    for action, data in frames.items():
        (folder / f"{action}.png").write_bytes(png(data, w, h))
    return {a: hashlib.sha256(data).hexdigest() for a, data in frames.items()}


def parse(output, repeats):
    fields = ("action index phase mounted total_us layout_us paint_us passes frames sync_us "
              "apply_us changes planned planning_us styled style_us digest install_us "
              "dispatch_us arrival_us painted execution_us transfer_us evaluated "
              "text_layout_us text_paint_us queue_us delivery_us syncs partial fallback").split()
    expected = [("mount", 0, "mount")]
    expected.extend((action, i, phase) for action in ACTIONS[1:]
                    for i in range(1, repeats + 1) for phase in ("down", "up"))
    records = []
    for line, step in zip(output.splitlines(), expected, strict=True):
        r = {k: (v if k in ("action", "phase", "digest", "fallback") else int(v))
             for k, v in zip(fields, line.split(), strict=True)}
        if (r["action"], r["index"], r["phase"]) != step:
            raise ValueError(f"missing step {step}")
        if r["arrival_us"] > r["total_us"] or r["frames"] < 1:
            raise ValueError(f"invalid frame timing {step}")
        if r["phase"] == "up":
            r["after_arrival_us"] = r["total_us"] - r["arrival_us"]
        records.append(r)
    return records


def compare(records, states):
    for r in records:
        toggled = (r["index"] - (r["phase"] == "down")) % 2
        name = r["action"] if toggled else "mount"
        if r["digest"] != states[name]:
            raise ValueError(f"inconsistent render for {r['action']} {r['index']} {r['phase']}")
