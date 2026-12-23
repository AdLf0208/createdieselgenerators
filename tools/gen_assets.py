#!/usr/bin/env python3
"""Regenerate every Create Diesel Generators asset from code constants.

Also writes the cement fluids' client looks (`data/<mod>/horizon/fluid/`),
whose tints share this file's palette with the bucket textures.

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
GIRDER_TEX = f"{MOD}:block/andesite_girder"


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
COPPER = (198, 112, 78, 255)
COPPER_DARK = (150, 80, 52, 255)
GRATE = (52, 50, 54, 255)
FLAME = (240, 160, 40, 255)


def blank(color):
    return [[color] * 16 for _ in range(16)]


def engine_side(base=ANDESITE, base_dark=ANDESITE_DARK, piston=IRON_LIGHT):
    px = blank(base)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = base_dark
            elif y in (2, 13) and 2 <= x <= 13:
                px[y][x] = IRON_DARK
            elif x in (3, 12) and 4 <= y <= 11:
                px[y][x] = IRON
    # Piston cylinders across the flank.
    for y in (5, 6, 9, 10):
        for x in range(4, 12):
            px[y][x] = piston if x % 4 else IRON_DARK
    return px


def engine_front(accent=BRASS, accent_dark=BRASS_DARK, **colors):
    px = engine_side(**colors)
    # The crank hub on the front face.
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            if dx * dx + dy * dy <= 16:
                px[y][x] = accent if (x + y) % 3 else accent_dark
            if dx * dx + dy * dy <= 4:
                px[y][x] = HUB
    return px


def engine_top(base_dark=IRON_DARK, band=DIESEL_DARK, rim=IRON):
    px = blank(base_dark)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = HUB
            elif y in (7, 8) and 3 <= x <= 12:
                px[y][x] = band
            elif x in (3, 12) and 3 <= y <= 12:
                px[y][x] = rim
    return px


def burner_side():
    px = blank(COPPER)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = COPPER_DARK
            elif y in (3, 12) and 2 <= x <= 13:
                px[y][x] = COPPER_DARK
            elif x in (2, 13) and 4 <= y <= 11:
                px[y][x] = IRON_DARK
    return px


def burner_front():
    px = burner_side()
    # The valve wheel on the front face.
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            if dx * dx + dy * dy <= 9:
                px[y][x] = IRON_LIGHT if (x + y) % 3 else IRON_DARK
            if dx * dx + dy * dy <= 1:
                px[y][x] = HUB
    return px


def burner_top():
    px = blank(COPPER_DARK)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = COPPER
            elif (x + y) % 4 == 0:
                px[y][x] = GRATE
            elif 5 <= x <= 10 and 5 <= y <= 10:
                px[y][x] = FLAME if (x + y) % 2 else DIESEL
    return px


def canister_side():
    # A metal tank: copper body, two iron bands, a dark seam down the middle.
    px = blank(COPPER)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = COPPER_DARK
            elif y in (4, 11):
                px[y][x] = IRON
            elif x in (7, 8):
                px[y][x] = COPPER_DARK
            elif (x + y) % 5 == 0:
                px[y][x] = DIESEL_DARK
    return px


def canister_top():
    px = blank(IRON_DARK)
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            if dx * dx + dy * dy <= 2:
                px[y][x] = HUB
            elif dx * dx + dy * dy <= 9:
                px[y][x] = DIESEL if (x + y) % 2 else DIESEL_DARK
            elif dx * dx + dy * dy <= 25:
                px[y][x] = IRON
            elif x in (0, 15) or y in (0, 15):
                px[y][x] = COPPER_DARK
    return px


def barrel_side():
    # A metal drum: iron body, panel seams, two riveted bands.
    px = blank(IRON)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = IRON_DARK
            elif y in (3, 12):
                px[y][x] = IRON_LIGHT if x % 4 else IRON_DARK
            elif x % 4 == 0:
                px[y][x] = IRON_DARK
    return px


def barrel_top():
    px = blank(IRON_DARK)
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            if dx * dx + dy * dy <= 2:
                px[y][x] = HUB
            elif dx * dx + dy * dy <= 16:
                px[y][x] = IRON
            elif dx * dx + dy * dy <= 36:
                px[y][x] = IRON_LIGHT if (x + y) % 2 else IRON
            elif x in (0, 15) or y in (0, 15):
                px[y][x] = HUB
    return px


def diesel_bucket(band=DIESEL):
    # A bucket silhouette with a fuel band across the middle rows.
    px = blank((0, 0, 0, 0))
    for y in range(16):
        for x in range(16):
            if 3 <= y <= 13 and 4 + (y - 3) // 3 <= x <= 11 - (y - 3) // 3:
                px[y][x] = IRON_LIGHT if y not in (9, 10) else band
                if x in (4, 11) or y == 13:
                    px[y][x] = IRON_DARK
    for x in range(4, 12):
        px[3][x] = IRON
    return px


def lighter_icon():
    # A pocket lighter: iron body, brass collar, ignition wheel and a spark.
    px = blank((0, 0, 0, 0))
    for y in range(4, 15):
        for x in range(5, 11):
            if x in (5, 10) or y == 14:
                px[y][x] = IRON_DARK
            else:
                px[y][x] = IRON if (x + y) % 3 else IRON_LIGHT
    for x in range(5, 11):
        px[4][x] = BRASS
    for x in range(6, 10):
        px[3][x] = BRASS_DARK
    px[3][7] = HUB
    px[1][8] = FLAME
    px[2][8] = DIESEL
    px[2][7] = FLAME
    return px


def sprayer_icon(ignited=False):
    # A spray gun: a fuel tank on the left, a brass nozzle to the right, a
    # trigger below it, and a flame at the tip for the lighter variant.
    px = blank((0, 0, 0, 0))
    for y in range(4, 14):
        for x in range(3, 9):
            if x in (3, 8) or y in (4, 13):
                px[y][x] = IRON_DARK
            elif y in (8, 9):
                px[y][x] = DIESEL
            else:
                px[y][x] = IRON if (x + y) % 3 else IRON_LIGHT
    for y in range(6, 9):
        for x in range(9, 13):
            px[y][x] = BRASS if y != 8 else BRASS_DARK
    px[6][13] = BRASS_DARK
    px[7][13] = BRASS_DARK
    for y in range(10, 13):
        px[y][6] = HUB
    px[10][7] = HUB
    px[12][7] = IRON_DARK
    if ignited:
        px[5][14] = FLAME
        px[6][14] = DIESEL
        px[5][15] = DIESEL
        px[6][15] = FLAME
    return px


# The scanner's gauge colour per model state (upstream's four item textures:
# rotating while searching, none, medium, high).
SCANNER_GAUGE = {
    "rotating": DIESEL,
    "none": (150, 150, 150, 255),
    "medium": (64, 170, 64, 255),
    "high": (214, 48, 48, 255),
}


def oil_scanner_icon(state="rotating"):
    # A handheld oil probe: an iron body, a brass emitter, a gauge window
    # coloured by the model state and a small antenna.
    gauge = SCANNER_GAUGE[state]
    gauge_dark = tuple(c * 2 // 3 if i < 3 else c for i, c in enumerate(gauge))
    px = blank((0, 0, 0, 0))
    for y in range(5, 13):
        for x in range(3, 10):
            if x in (3, 9) or y in (5, 12):
                px[y][x] = IRON_DARK
            else:
                px[y][x] = IRON if (x + y) % 3 else IRON_LIGHT
    for y in range(7, 10):
        px[y][10] = BRASS
        px[y][11] = BRASS_DARK
    # The gauge window: the state colour checkered with its darker shade, so
    # the four models read apart even in the hotbar icon.
    for y in range(6, 11):
        for x in range(4, 9):
            px[y][x] = gauge if (x + y) % 2 else gauge_dark
    for x in range(4, 9):
        px[5][x] = HUB
    px[4][4] = IRON_DARK
    px[3][4] = IRON_DARK
    return px


def asphalt_tex():
    # A dark tar surface: a grey base with darker chips and a few light flecks.
    px = blank((72, 72, 74, 255))
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = (48, 48, 50, 255)
            elif (x * 7 + y * 13) % 11 == 0:
                px[y][x] = (52, 52, 54, 255)
            elif (x * 5 + y * 3) % 17 == 0:
                px[y][x] = (96, 96, 98, 255)
    return px


def chip_wood_side():
    # Packed wood chips: vertical grain with darker seams.
    px = blank((150, 116, 74, 255))
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = (110, 82, 48, 255)
            elif x % 4 == 0:
                px[y][x] = (120, 90, 54, 255)
            elif (x * 3 + y * 5) % 9 == 0:
                px[y][x] = (168, 132, 86, 255)
    return px


def chip_wood_top():
    # The end grain: concentric rings around the centre.
    px = blank((168, 132, 86, 255))
    for y in range(16):
        for x in range(16):
            dx, dy = x - 7.5, y - 7.5
            ring = int((dx * dx + dy * dy) ** 0.5)
            if x in (0, 15) or y in (0, 15):
                px[y][x] = (110, 82, 48, 255)
            elif ring % 3 == 0:
                px[y][x] = (140, 106, 64, 255)
    return px


def sheet_metal():
    # A brushed steel plate: horizontal streaks, a frame and four rivets.
    px = blank((168, 170, 174, 255))
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = (120, 122, 126, 255)
            elif y % 4 == 0:
                px[y][x] = (150, 152, 156, 255)
            elif x % 5 == 0:
                px[y][x] = (158, 160, 164, 255)
    for rx, ry in ((3, 3), (12, 3), (3, 12), (12, 12)):
        px[ry][rx] = (104, 106, 110, 255)
    return px


def girder_tex():
    # Andesite: grey stone with darker mottling and a banded edge.
    px = blank((122, 120, 122, 255))
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = (88, 86, 90, 255)
            elif (x + y) % 7 == 0:
                px[y][x] = (104, 102, 106, 255)
            elif (x * 2 + y) % 11 == 0:
                px[y][x] = (136, 134, 136, 255)
    return px


def turret_tex():
    # A copper gun mount: riveted copper plate around a dark barrel bore.
    px = blank(COPPER)
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y in (0, 15):
                px[y][x] = COPPER_DARK
            elif (x + y) % 5 == 0:
                px[y][x] = COPPER_DARK
    for x, y in ((2, 2), (13, 2), (2, 13), (13, 13)):
        px[y][x] = BRASS
        px[y][x + 1] = BRASS_DARK
    for y in range(6, 10):
        for x in range(6, 10):
            px[y][x] = GRATE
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


def engine_model(stem):
    return {
        "textures": {
            "side": f"{MOD}:block/{stem}_side",
            "front": f"{MOD}:block/{stem}_front",
            "top": f"{MOD}:block/{stem}_top",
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


def cube_all(tex):
    return {"parent": "minecraft:block/cube_all", "textures": {"all": tex}}


def cube_column(side, end):
    return {"parent": "minecraft:block/cube_column", "textures": {"side": side, "end": end}}


def box_model(boxes, texture):
    faces = ("down", "up", "north", "south", "west", "east")
    return {
        "textures": {"all": texture},
        "elements": [
            {
                "from": box[:3],
                "to": box[3:],
                "faces": {face: {"texture": "all"} for face in faces},
            }
            for box in boxes
        ],
    }


def panel_model(horizontal):
    # The 2-pixel plate on the block's up face: the blockstate rotations put it
    # on the face `facing` names, exactly as end_rod's table does.
    plate = {
        "from": [0, 14, 0],
        "to": [16, 16, 16],
        "faces": {
            "down": {"texture": "plate", "uv": [0, 0, 16, 16]},
            "up": {"texture": "plate", "uv": [0, 0, 16, 16]},
            "north": {"texture": "plate", "uv": [0, 0, 16, 2]},
            "south": {"texture": "plate", "uv": [0, 0, 16, 2]},
            "west": {"texture": "plate", "uv": [0, 0, 16, 2]},
            "east": {"texture": "plate", "uv": [0, 0, 16, 2]},
        },
    }
    if horizontal:
        for face in ("down", "up"):
            plate["faces"][face]["rotation"] = 90
    return {"textures": {"plate": f"{MOD}:block/sheet_metal"}, "elements": [plate]}

# The oil barrel's 17 `color` values: the 16 dye colours in dye order, then
# `none` (upstream's OilBarrelColor enum default).
BARREL_COLOURS = (
    "white", "orange", "magenta", "light_blue", "yellow", "lime", "pink",
    "gray", "light_gray", "cyan", "purple", "blue", "brown", "green", "red",
    "black", "none",
)

# One row per engine tier: block id, upstream display name, the texture stem,
# and the palette each face generator uses.
TIERS = (
    {
        "name": "diesel_engine", "label": "Diesel Engine", "stem": "engine",
        "side": {}, "front": {}, "top": {},
    },
    {
        "name": "large_diesel_engine", "label": "Modular Diesel Engine",
        "stem": "large_engine",
        "side": {"base": (110, 98, 88, 255), "base_dark": (78, 68, 60, 255), "piston": BRASS},
        "front": {"accent": BRASS, "accent_dark": BRASS_DARK},
        "top": {"base_dark": IRON_DARK, "band": DIESEL_DARK, "rim": BRASS},
    },
    {
        "name": "huge_diesel_engine", "label": "Huge Diesel Engine",
        "stem": "huge_engine",
        "side": {"base": IRON_DARK, "base_dark": HUB, "piston": IRON_LIGHT},
        "front": {"accent": DIESEL, "accent_dark": DIESEL_DARK},
        "top": {"base_dark": HUB, "band": DIESEL, "rim": IRON_LIGHT},
    },
)


# The 16 cement colours in the jar's DyeColor order: name and the RGB its
# fluid look and bucket band draw with. They are the port's own palette.
CEMENT_COLOURS = (
    ("white", (0xFF, 0xFF, 0xFF)),
    ("orange", (0xF9, 0x80, 0x1D)),
    ("magenta", (0xC7, 0x4E, 0xBD)),
    ("light_blue", (0x3A, 0xB3, 0xDA)),
    ("yellow", (0xFE, 0xD8, 0x3D)),
    ("lime", (0x80, 0xC7, 0x1F)),
    ("pink", (0xF3, 0x8B, 0xAA)),
    ("gray", (0x47, 0x4F, 0x52)),
    ("light_gray", (0x9D, 0x9D, 0x97)),
    ("cyan", (0x16, 0x9C, 0x9C)),
    ("purple", (0x89, 0x32, 0xB8)),
    ("blue", (0x3C, 0x44, 0xAA)),
    ("brown", (0x83, 0x54, 0x32)),
    ("green", (0x5E, 0x7C, 0x16)),
    ("red", (0xB0, 0x2E, 0x26)),
    ("black", (0x1D, 0x1D, 0x21)),
)


def generated_files():
    files = {}

    def put(rel, data):
        files[rel] = data if isinstance(data, bytes) else (json.dumps(data, indent=2) + "\n").encode()

    lang = {"itemGroup.createdieselgenerators.main": "Create Diesel Generators"}
    for tier in TIERS:
        name, stem = tier["name"], tier["stem"]
        put(f"textures/block/{stem}_side.png", png_rgba(16, 16, engine_side(**tier["side"])))
        put(f"textures/block/{stem}_front.png", png_rgba(16, 16, engine_front(**tier["side"], **tier["front"])))
        put(f"textures/block/{stem}_top.png", png_rgba(16, 16, engine_top(**tier["top"])))

        put(f"models/block/{name}.json", engine_model(stem))
        put(f"models/item/{name}.json", {"parent": f"{MOD}:block/{name}"})

        variants = {}
        for facing, rot in FACING_ROT.items():
            for lit in ("false", "true"):
                entry = {"model": f"{MOD}:block/{name}"}
                entry.update(rot)
                variants[f"facing={facing},lit={lit}"] = entry
        put(f"blockstates/{name}.json", {"variants": variants})
        put(f"items/{name}.json", {"model": {"type": "minecraft:model", "model": f"{MOD}:block/{name}"}})
        lang[f"block.createdieselgenerators.{name}"] = tier["label"]

    # The burner: furnace template with declared `axis` + `blaze` states, its
    # own `lit`; the model turns 90 degrees on the x axis as upstream's does.
    put("textures/block/burner_side.png", png_rgba(16, 16, burner_side()))
    put("textures/block/burner_front.png", png_rgba(16, 16, burner_front()))
    put("textures/block/burner_top.png", png_rgba(16, 16, burner_top()))
    put("models/block/burner.json", engine_model("burner"))
    put("models/item/burner.json", {"parent": f"{MOD}:block/burner"})
    put("items/burner.json", {"model": {"type": "minecraft:model", "model": f"{MOD}:block/burner"}})
    variants = {}
    for facing, _rot in FACING_ROT.items():
        for lit in ("false", "true"):
            for axis in ("x", "z"):
                for blaze in ("none", "smouldering", "fading", "kindled", "seething"):
                    entry = {"model": f"{MOD}:block/burner"}
                    if axis == "x":
                        entry["y"] = 90
                    variants[f"axis={axis},blaze={blaze},facing={facing},lit={lit}"] = entry
    put("blockstates/burner.json", {"variants": variants})
    lang["block.createdieselgenerators.burner"] = "Burner"

    # The canister: beacon template with a declared six-way `facing`; the model
    # is a vertical tank turned by the blockstate for the horizontal facings.
    put("textures/block/canister_side.png", png_rgba(16, 16, canister_side()))
    put("textures/block/canister_top.png", png_rgba(16, 16, canister_top()))
    put("models/block/canister.json", {
        "textures": {"side": f"{MOD}:block/canister_side", "top": f"{MOD}:block/canister_top"},
        "elements": [{
            "from": [2, 0, 2], "to": [14, 16, 14],
            "faces": {
                "down": {"texture": "top"}, "up": {"texture": "top"},
                "north": {"texture": "side"}, "south": {"texture": "side"},
                "west": {"texture": "side"}, "east": {"texture": "side"},
            },
        }],
    })
    put("models/item/canister.json", {"parent": f"{MOD}:block/canister"})
    put("items/canister.json", {"model": {"type": "minecraft:model", "model": f"{MOD}:block/canister"}})
    variants = {
        "facing=up": {},
        "facing=down": {"x": 180},
        "facing=north": {"x": 90},
        "facing=south": {"x": 90, "y": 180},
        "facing=east": {"x": 90, "y": 90},
        "facing=west": {"x": 90, "y": 270},
    }
    put("blockstates/canister.json", {"variants": variants})
    lang["block.createdieselgenerators.canister"] = "Canister"

    # The oil barrel: beacon template with declared `axis` + `color`; one model,
    # the blockstate turns it per axis (the colour is a state only - upstream's
    # connected colour textures are client rendering, not ported).
    put("textures/block/oil_barrel_side.png", png_rgba(16, 16, barrel_side()))
    put("textures/block/oil_barrel_top.png", png_rgba(16, 16, barrel_top()))
    put("models/block/oil_barrel.json", {
        "textures": {
            "end": f"{MOD}:block/oil_barrel_top",
            "side": f"{MOD}:block/oil_barrel_side",
        },
        "elements": [{
            "from": [0, 0, 0], "to": [16, 16, 16],
            "faces": {
                "down": {"texture": "end"}, "up": {"texture": "end"},
                "north": {"texture": "side"}, "south": {"texture": "side"},
                "west": {"texture": "side"}, "east": {"texture": "side"},
            },
        }],
    })
    put("models/item/oil_barrel.json", {"parent": f"{MOD}:block/oil_barrel"})
    put("items/oil_barrel.json", {"model": {"type": "minecraft:model", "model": f"{MOD}:block/oil_barrel"}})
    barrel_variants = {}
    for axis, rot in (("y", {}), ("z", {"x": 90}), ("x", {"x": 90, "y": 90})):
        for colour in BARREL_COLOURS:
            entry = {"model": f"{MOD}:block/oil_barrel"}
            entry.update(rot)
            barrel_variants[f"axis={axis},color={colour}"] = entry
    put("blockstates/oil_barrel.json", {"variants": barrel_variants})
    lang["block.createdieselgenerators.oil_barrel"] = "Oil Barrel"

    put("textures/item/diesel_bucket.png", png_rgba(16, 16, diesel_bucket()))
    put("models/item/diesel_bucket.json", {
        "parent": "minecraft:item/generated",
        "textures": {"layer0": f"{MOD}:item/diesel_bucket"},
    })
    put("items/diesel_bucket.json", {"model": {"type": "minecraft:model", "model": f"{MOD}:item/diesel_bucket"}})
    lang["item.createdieselgenerators.diesel_bucket"] = "Diesel Bucket"

    # The other upstream fluids with bucket items: the four remaining fuels
    # and crude oil, which has a bucket but no fuel_type row (it never burns).
    fuel_buckets = (
        ("biodiesel", "Biodiesel", (88, 156, 60, 255)),
        ("gasoline", "Gasoline", (150, 88, 170, 255)),
        ("ethanol", "Ethanol", (150, 190, 210, 255)),
        ("plant_oil", "Plant Oil", (160, 170, 60, 255)),
        ("crude_oil", "Crude Oil", (58, 48, 34, 255)),
    )
    for stem, label, band in fuel_buckets:
        put(f"textures/item/{stem}_bucket.png", png_rgba(16, 16, diesel_bucket(band)))
        put(f"models/item/{stem}_bucket.json", {
            "parent": "minecraft:item/generated",
            "textures": {"layer0": f"{MOD}:item/{stem}_bucket"},
        })
        put(f"items/{stem}_bucket.json", {"model": {"type": "minecraft:model", "model": f"{MOD}:item/{stem}_bucket"}})
        lang[f"item.createdieselgenerators.{stem}_bucket"] = f"{label} Bucket"

    # The lighter: upstream's fuel-carrying ignition tool (one static model;
    # the open/ignited variants are client rendering, not ported).
    put("textures/item/lighter.png", png_rgba(16, 16, lighter_icon()))
    put("models/item/lighter.json", {
        "parent": "minecraft:item/generated",
        "textures": {"layer0": f"{MOD}:item/lighter"},
    })
    put("items/lighter.json", {"model": {"type": "minecraft:model", "model": f"{MOD}:item/lighter"}})
    lang["item.createdieselgenerators.lighter"] = "Lighter"

    # The chemical sprayer and its lighter variant: upstream's fluid-spraying
    # tool (one static model each; the projectile, particles and held pose are
    # client rendering, not ported).
    for stem, label, ignited in (
        ("chemical_sprayer", "Chemical Sprayer", False),
        ("chemical_sprayer_lighter", "Chemical Sprayer With Lighter", True),
    ):
        put(f"textures/item/{stem}.png", png_rgba(16, 16, sprayer_icon(ignited)))
        put(f"models/item/{stem}.json", {
            "parent": "minecraft:item/generated",
            "textures": {"layer0": f"{MOD}:item/{stem}"},
        })
        put(f"items/{stem}.json", {"model": {"type": "minecraft:model", "model": f"{MOD}:item/{stem}"}})
        lang[f"item.createdieselgenerators.{stem}"] = label

    # The oil scanner: upstream's chunk-oil probe. Its four models are chosen
    # by the stored scan state through the port's own range_dispatch property
    # (`createdieselgenerators:oil_scanner_state`, answered in src/lib.rs);
    # the rotating one is the base and the fallback.
    for state in ("rotating", "none", "medium", "high"):
        put(f"textures/item/oil_scanner_{state}.png", png_rgba(16, 16, oil_scanner_icon(state)))
        put(f"models/item/oil_scanner_{state}.json", {
            "parent": "minecraft:item/generated",
            "textures": {"layer0": f"{MOD}:item/oil_scanner_{state}"},
        })
    put("items/oil_scanner.json", {"model": {
        "type": "minecraft:range_dispatch",
        "property": f"{MOD}:oil_scanner_state",
        "scale": 1.0,
        "entries": [
            {"threshold": 0.0, "model": {"type": "minecraft:model", "model": f"{MOD}:item/oil_scanner_rotating"}},
            {"threshold": 1.0, "model": {"type": "minecraft:model", "model": f"{MOD}:item/oil_scanner_none"}},
            {"threshold": 2.0, "model": {"type": "minecraft:model", "model": f"{MOD}:item/oil_scanner_medium"}},
            {"threshold": 3.0, "model": {"type": "minecraft:model", "model": f"{MOD}:item/oil_scanner_high"}},
        ],
        "fallback": {"type": "minecraft:model", "model": f"{MOD}:item/oil_scanner_rotating"},
    }})
    lang["item.createdieselgenerators.oil_scanner"] = "Oil Scanner"

    # The cement family: 16 world fluids. The fluid block draws as the fluid
    # (water's empty model shape), the bucket is the fuel bucket silhouette
    # with the cement's band, and the fluid look tints water's textures.
    for name, rgb in CEMENT_COLOURS:
        label = " ".join(word.capitalize() for word in name.split("_"))
        put(f"blockstates/{name}_cement.json",
            {"variants": {"": {"model": f"{MOD}:block/{name}_cement"}}})
        put(f"models/block/{name}_cement.json",
            {"textures": {"particle": "minecraft:block/water_still"}})
        put(f"textures/item/{name}_cement_bucket.png",
            png_rgba(16, 16, diesel_bucket((*rgb, 255))))
        put(f"models/item/{name}_cement_bucket.json", {
            "parent": "minecraft:item/generated",
            "textures": {"layer0": f"{MOD}:item/{name}_cement_bucket"},
        })
        put(f"items/{name}_cement_bucket.json",
            {"model": {"type": "minecraft:model", "model": f"{MOD}:item/{name}_cement_bucket"}})
        lang[f"block.createdieselgenerators.{name}_cement"] = f"{label} Concrete"
        lang[f"item.createdieselgenerators.{name}_cement_bucket"] = f"{label} Concrete Bucket"
        tint = 0xFF000000 | (rgb[0] << 16) | (rgb[1] << 8) | rgb[2]
        put(f"data/{MOD}/horizon/fluid/{name}_cement.json", {"tint": tint})

    # --- the decorative content set: template-backed blocks ---
    # Every texture is procedural (palette-based); no upstream pixel is read.
    put("textures/block/asphalt.png", png_rgba(16, 16, asphalt_tex()))
    put("textures/block/chip_wood_side.png", png_rgba(16, 16, chip_wood_side()))
    put("textures/block/chip_wood_top.png", png_rgba(16, 16, chip_wood_top()))
    put("textures/block/sheet_metal.png", png_rgba(16, 16, sheet_metal()))
    put("textures/block/andesite_girder.png", png_rgba(16, 16, girder_tex()))

    def block_item(name, label, model=None):
        target = f"{MOD}:block/{model or name}"
        put(f"models/item/{name}.json", {"parent": target})
        put(f"items/{name}.json", {"model": {"type": "minecraft:model", "model": target}})
        lang[f"block.createdieselgenerators.{name}"] = label

    def pillar_states(name):
        model = f"{MOD}:block/{name}"
        return {
            "axis=y": {"model": model},
            "axis=x": {"model": model, "x": 90, "y": 90},
            "axis=z": {"model": model, "x": 90},
        }

    # Plain and column blocks.
    put("models/block/asphalt_block.json", cube_all(f"{MOD}:block/asphalt"))
    put("blockstates/asphalt_block.json", {"variants": {"": {"model": f"{MOD}:block/asphalt_block"}}})
    block_item("asphalt_block", "Asphalt Block")
    for name, label in (("chip_wood_block", "Chip Wood Block"), ("chip_wood_beam", "Chip Wood Beam")):
        put(f"models/block/{name}.json",
            cube_column(f"{MOD}:block/chip_wood_side", f"{MOD}:block/chip_wood_top"))
        put(f"blockstates/{name}.json", {"variants": pillar_states(name)})
        block_item(name, label)

    # Slabs and stairs (vanilla parent geometry, our textures).
    YAW = {"east": 0, "south": 90, "west": 180, "north": 270}
    for stem, label in (("asphalt", "Asphalt"), ("chip_wood", "Chip Wood")):
        if stem == "asphalt":
            textures = {"bottom": f"{MOD}:block/asphalt", "top": f"{MOD}:block/asphalt",
                        "side": f"{MOD}:block/asphalt"}
            double = "asphalt_block"
        else:
            textures = {"bottom": f"{MOD}:block/chip_wood_top", "top": f"{MOD}:block/chip_wood_top",
                        "side": f"{MOD}:block/chip_wood_side"}
            double = "chip_wood_block"
        slab = f"{stem}_slab"
        put(f"models/block/{slab}.json", {"parent": "minecraft:block/slab", "textures": textures})
        put(f"models/block/{slab}_top.json", {"parent": "minecraft:block/slab_top", "textures": textures})
        variants = {}
        for water in ("false", "true"):
            variants[f"type=bottom,waterlogged={water}"] = {"model": f"{MOD}:block/{slab}"}
            variants[f"type=top,waterlogged={water}"] = {"model": f"{MOD}:block/{slab}_top"}
            variants[f"type=double,waterlogged={water}"] = {"model": f"{MOD}:block/{double}"}
        put(f"blockstates/{slab}.json", {"variants": variants})
        block_item(slab, f"{label} Slab", model=slab)

        stairs = f"{stem}_stairs"
        for shape, parent in (("", "stairs"), ("_inner", "inner_stairs"), ("_outer", "outer_stairs")):
            put(f"models/block/{stairs}{shape}.json",
                {"parent": f"minecraft:block/{parent}", "textures": textures})
        variants = {}
        for facing, yaw in YAW.items():
            for half in ("bottom", "top"):
                for shape in ("straight", "inner_left", "inner_right", "outer_left", "outer_right"):
                    if half == "bottom":
                        turn = 270 if shape in ("inner_left", "outer_left") else 0
                    else:
                        turn = 90 if shape in ("inner_right", "outer_right") else 0
                    y = (yaw + turn) % 360
                    model = stairs + ("" if shape == "straight" else ("_inner" if shape.startswith("inner") else "_outer"))
                    for water in ("false", "true"):
                        entry = {"model": f"{MOD}:block/{model}"}
                        if half == "top":
                            entry["x"] = 180
                        if y:
                            entry["y"] = y
                        variants[f"facing={facing},half={half},shape={shape},waterlogged={water}"] = entry
        put(f"blockstates/{stairs}.json", {"variants": variants})
        block_item(stairs, f"{label} Stairs", model=stairs)

    # The sheet metal panel: facing (six-way), roll and waterlogged.
    put("models/block/sheet_metal_panel.json", panel_model(False))
    put("models/block/sheet_metal_panel_horizontal.json", panel_model(True))
    panel_rot = {"up": {}, "down": {"x": 180}, "north": {"x": 90},
                 "south": {"x": 90, "y": 180}, "east": {"x": 90, "y": 90},
                 "west": {"x": 90, "y": 270}}
    variants = {}
    for facing, rot in panel_rot.items():
        for roll in ("false", "true"):
            for water in ("false", "true"):
                rolled = roll == "true" and facing in ("north", "south", "east", "west")
                entry = {"model": f"{MOD}:block/sheet_metal_panel" + ("_horizontal" if rolled else "")}
                entry.update(rot)
                variants[f"facing={facing},roll={roll},waterlogged={water}"] = entry
    put("blockstates/sheet_metal_panel.json", {"variants": variants})
    block_item("sheet_metal_panel", "Sheet Metal Panel")

    # The andesite girder: a pole with x/z arms and top/bottom caps.
    put("models/block/andesite_girder_pole.json", box_model([[6, 0, 6, 10, 16, 10]], GIRDER_TEX))
    put("models/block/andesite_girder_arm_x.json", box_model([[0, 6, 6, 16, 10, 10]], GIRDER_TEX))
    put("models/block/andesite_girder_arm_z.json", box_model([[6, 6, 0, 10, 10, 16]], GIRDER_TEX))
    put("models/block/andesite_girder_cap_top.json", box_model([[4, 14, 4, 12, 16, 12]], GIRDER_TEX))
    put("models/block/andesite_girder_cap_bottom.json", box_model([[4, 0, 4, 12, 2, 12]], GIRDER_TEX))
    put("blockstates/andesite_girder.json", {"multipart": [
        {"apply": {"model": f"{MOD}:block/andesite_girder_pole"}},
        {"when": {"x": "true"}, "apply": {"model": f"{MOD}:block/andesite_girder_arm_x"}},
        {"when": {"z": "true"}, "apply": {"model": f"{MOD}:block/andesite_girder_arm_z"}},
        {"when": {"top": "true"}, "apply": {"model": f"{MOD}:block/andesite_girder_cap_top"}},
        {"when": {"bottom": "true"}, "apply": {"model": f"{MOD}:block/andesite_girder_cap_bottom"}},
    ]})
    block_item("andesite_girder", "Andesite Girder", model="andesite_girder_pole")

    # The chemical turret: the two upstream collision boxes plus a stubby
    # barrel, all on one procedurally drawn copper texture.
    put("textures/block/chemical_turret.png", png_rgba(16, 16, turret_tex()))
    turret_faces = {
        face: {"texture": "tex"}
        for face in ("down", "up", "north", "south", "west", "east")
    }
    put("models/block/chemical_turret.json", {
        "textures": {"tex": f"{MOD}:block/chemical_turret"},
        "elements": [
            {"from": [0, 0, 0], "to": [16, 6, 16], "faces": turret_faces},
            {"from": [1, 6, 1], "to": [15, 15, 15], "faces": turret_faces},
            {"from": [6, 8, 15], "to": [10, 12, 16], "faces": turret_faces},
        ],
    })
    put("blockstates/chemical_turret.json",
        {"variants": {"": {"model": f"{MOD}:block/chemical_turret"}}})
    block_item("chemical_turret", "Chemical Turret")

    put("lang/en_us.json", lang)
    return files


def main():
    check = "--check" in sys.argv[1:]
    files = generated_files()
    files["../icon.png"] = png_rgba(64, 64, icon_pixels())

    bad = []
    for rel, data in sorted(files.items()):
        if rel == "../icon.png":
            path = ROOT / "icon.png"
        elif rel.startswith("data/"):
            path = ROOT / rel
        else:
            path = ASSETS / rel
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
