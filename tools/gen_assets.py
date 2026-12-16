#!/usr/bin/env python3
"""Regenerate every Create Diesel Generators slice-1 asset from code constants.

Run:  python3 tools/gen_assets.py          # write assets/ + icon.png
      python3 tools/gen_assets.py --check  # exit 1 if files differ from generated

The upstream licence is MIT (including assets: the jar's mods.toml and the
repo LICENSE carry no asset split), so carrying jar assets would be lawful;
this port nevertheless regenerates every texture/model/lang procedurally —
the generator never opens the upstream jar, and the jar-derived asset byte
count is 0 (provenance in the slice evidence).
"""
import json
import struct
import sys
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets" / "createdieselgenerators"
MOD = "createdieselgenerators"


def png_rgba(width, height, pixels):
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    raw = b"".join(b"\x00" + b"".join(struct.pack("4B", *px) for px in row) for row in pixels)
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")


IRON = (138, 141, 145, 255)
IRON_DARK = (96, 99, 104, 255)
IRON_LIGHT = (176, 179, 184, 255)
BRASS = (196, 154, 74, 255)
BRASS_DARK = (150, 114, 48, 255)
ANDESITE = (122, 120, 122, 255)
ANDESITE_DARK = (88, 86, 90, 255)
DIESEL = (212, 160, 32, 255)
DIESEL_DARK = (140, 100, 16, 255)
HUB = (64, 62, 66, 255)


def blank(color):
    return [[color] * 16 for _ in range(16)]


def engine_side():
    px = blank(ANDESITE)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = ANDESITE_DARK
            elif y in (2, 13) and 2 <= x <= 13:
                px[y][x] = IRON_DARK
            elif x in (3, 12) and 4 <= y <= 11:
                px[y][x] = IRON
    # Piston cylinders across the flank.
    for y in (5, 6, 9, 10):
        for x in range(4, 12):
            px[y][x] = IRON_LIGHT if x % 4 else IRON_DARK
    return px


def engine_front():
    px = engine_side()
    # The crank hub on the front face.
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            if dx * dx + dy * dy <= 16:
                px[y][x] = BRASS if (x + y) % 3 else BRASS_DARK
            if dx * dx + dy * dy <= 4:
                px[y][x] = HUB
    return px


def engine_top():
    px = blank(IRON_DARK)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = HUB
            elif y in (7, 8) and 3 <= x <= 12:
                px[y][x] = DIESEL_DARK
            elif x in (3, 12) and 3 <= y <= 12:
                px[y][x] = IRON
    return px


def diesel_bucket():
    # A bucket silhouette with a diesel band across the middle rows.
    px = blank((0, 0, 0, 0))
    for y in range(16):
        for x in range(16):
            if 3 <= y <= 13 and 4 + (y - 3) // 3 <= x <= 11 - (y - 3) // 3:
                px[y][x] = IRON_LIGHT if y not in (9, 10) else DIESEL
                if x in (4, 11) or y == 13:
                    px[y][x] = IRON_DARK
    for x in range(4, 12):
        px[3][x] = IRON
    return px


def icon_pixels(size=64):
    px = [[(0, 0, 0, 0)] * size for _ in range(size)]
    c = size / 2 - 0.5
    for y in range(size):
        for x in range(size):
            dx, dy = x - c, y - c
            dist = (dx * dx + dy * dy) ** 0.5
            if dist <= size * 0.16:
                px[y][x] = HUB
            elif dist <= size * 0.34:
                px[y][x] = BRASS if (x + y) % 6 else BRASS_DARK
            elif dist <= size * 0.46 and (abs(dx) < size * 0.07 or abs(dy) < size * 0.07
                                          or (abs(abs(dx) - abs(dy)) < size * 0.06)):
                px[y][x] = ANDESITE_DARK
    return px


def engine_model():
    return {
        "textures": {
            "side": f"{MOD}:block/engine_side",
            "front": f"{MOD}:block/engine_front",
            "top": f"{MOD}:block/engine_top",
        },
        "elements": [{
            "from": [0, 0, 0], "to": [16, 16, 16],
            "faces": {
                "down": {"texture": "side"}, "up": {"texture": "top"},
                "north": {"texture": "side"}, "south": {"texture": "front"},
                "west": {"texture": "side"}, "east": {"texture": "side"},
            },
        }],
    }


FACING_ROT = {
    "south": {}, "west": {"y": 90}, "north": {"y": 180}, "east": {"y": 270},
    "up": {"x": 270}, "down": {"x": 90},
}


def generated_files():
    files = {}

    def put(rel, data):
        files[rel] = data if isinstance(data, bytes) else (json.dumps(data, indent=2) + "\n").encode()

    put("textures/block/engine_side.png", png_rgba(16, 16, engine_side()))
    put("textures/block/engine_front.png", png_rgba(16, 16, engine_front()))
    put("textures/block/engine_top.png", png_rgba(16, 16, engine_top()))
    put("textures/item/diesel_bucket.png", png_rgba(16, 16, diesel_bucket()))

    put("models/block/diesel_engine.json", engine_model())
    put("models/item/diesel_engine.json", {"parent": f"{MOD}:block/diesel_engine"})
    put("models/item/diesel_bucket.json", {
        "parent": "minecraft:item/generated",
        "textures": {"layer0": f"{MOD}:item/diesel_bucket"},
    })

    variants = {}
    for facing, rot in FACING_ROT.items():
        for lit in ("false", "true"):
            entry = {"model": f"{MOD}:block/diesel_engine"}
            entry.update(rot)
            variants[f"facing={facing},lit={lit}"] = entry
    put("blockstates/diesel_engine.json", {"variants": variants})
    put("items/diesel_engine.json", {"model": {"type": "minecraft:model", "model": f"{MOD}:block/diesel_engine"}})
    put("items/diesel_bucket.json", {"model": {"type": "minecraft:model", "model": f"{MOD}:item/diesel_bucket"}})

    put("lang/en_us.json", {
        "block.createdieselgenerators.diesel_engine": "Diesel Engine",
        "item.createdieselgenerators.diesel_bucket": "Diesel Bucket",
        "itemGroup.createdieselgenerators.main": "Create Diesel Generators",
    })
    return files


def main():
    check = "--check" in sys.argv[1:]
    files = generated_files()
    files["../icon.png"] = png_rgba(64, 64, icon_pixels())

    bad = []
    for rel, data in sorted(files.items()):
        path = ROOT / "icon.png" if rel == "../icon.png" else ASSETS / rel
        if check:
            if not path.exists() or path.read_bytes() != data:
                bad.append(str(path.relative_to(ROOT)))
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            print(f"wrote {path.relative_to(ROOT)} ({len(data)} B)")

    if check:
        if bad:
            print("STALE (regenerate with tools/gen_assets.py):")
            for path in bad:
                print(f"  {path}")
            return 1
        print(f"assets up to date ({len(files)} files, all generated by this script)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
