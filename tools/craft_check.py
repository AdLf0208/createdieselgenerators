#!/usr/bin/env python3
"""Craft the carried asphalt recipe in a real crafting table, plus a control.

Called by `tools/e2e.sh` with the open game's control socket. The crafting
table exposes the 3x3 grid as slots 100-108 (row-major) and the result as 200
(`ctl screen`). This:

1. resets the table and clears the inventory;
2. gives exactly the jar recipe's ingredients (4 sand, 1 crude-oil bucket,
   4 gravel);
3. places them in the jar pattern (SSS / SCG / GGG) with right-clicks;
4. asserts the result's **id and count** (8 asphalt blocks);
5. shift-clicks the result into the inventory and asserts it arrived and the
   sand was consumed;
6. repeats with a stick where the crude-oil bucket belongs: the result must
   stay empty (the control).

    python3 tools/craft_check.py SOCK CTL X Y Z
"""
import json
import subprocess
import sys

# The crafting table's grid, row-major, and its result.
GRID = {
    "tl": 100, "tm": 101, "tr": 102,
    "ml": 103, "mm": 104, "mr": 105,
    "bl": 106, "bm": 107, "br": 108,
}
RESULT = 200


def main():
    sock, ctl, x, y, z = sys.argv[1:6]

    def run(*args):
        out = subprocess.run([ctl, "--socket", sock, *args], text=True, capture_output=True)
        try:
            return json.loads(out.stdout)
        except json.JSONDecodeError:
            raise SystemExit(f"ctl {' '.join(args)}: {out.stdout}{out.stderr}")

    def wait(ticks=4):
        run("wait", str(ticks))

    def slots():
        screen = run("screen")
        if "slots" not in screen:
            raise SystemExit(f"no menu is open: {screen}")
        return screen["slots"]

    def find(item):
        for slot in slots():
            if slot.get("item") == item:
                return slot["slot"]
        raise SystemExit(f"missing ingredient {item} in the inventory")

    def result():
        stack = [s for s in slots() if s["slot"] == RESULT]
        if not stack or not stack[0].get("item"):
            return None
        return stack[0]

    def count(item):
        return run("inventory").get("counts", {}).get(item, 0)

    def place(item, targets):
        # One pickup per target: a stack-1 ingredient (the bucket) cannot fill
        # two slots from one held stack.
        for target in targets:
            slot = find(item)
            run("click-slot", str(slot))
            wait(1)
            run("click-slot", str(target), "right")
            wait(1)
            run("click-slot", str(slot))
            wait(1)

    def setup(ingredients):
        try:
            run("close")
        except SystemExit:
            pass
        wait(4)
        run("setblock", x, y, z, "minecraft:air")
        run("setblock", x, y, z, "minecraft:crafting_table")
        wait(2)
        run("command", f"tp @s {float(x) - 0.5} {y} {float(z) + 0.5}")
        wait(3)
        run("command", "clear @s")
        for item, n in ingredients:
            run("give", item, str(n))
        wait(3)
        run("interact", x, y, z)
        wait(5)

    failures = []

    # The jar's asphalt_block recipe: SSS / SCG / GGG -> 8 asphalt blocks.
    setup([("minecraft:sand", 4), ("createdieselgenerators:crude_oil_bucket", 1),
           ("minecraft:gravel", 4)])
    place("minecraft:sand", [GRID["tl"], GRID["tm"], GRID["tr"], GRID["ml"]])
    place("createdieselgenerators:crude_oil_bucket", [GRID["mm"]])
    place("minecraft:gravel", [GRID["mr"], GRID["bl"], GRID["bm"], GRID["br"]])
    got = result()
    print(f"asphalt recipe result -> {json.dumps(got)}")
    if not got or got.get("item") != "createdieselgenerators:asphalt_block" or got.get("count") != 8:
        failures.append(f"asphalt recipe: expected 8 asphalt_block, got {got}")
    else:
        run("click-slot", str(RESULT), "shift")
        wait(4)
        made = count("createdieselgenerators:asphalt_block")
        left = count("minecraft:sand")
        print(f"asphalt in inventory -> {made}, sand left -> {left}")
        if made < 8:
            failures.append(f"asphalt recipe: only {made} reached the inventory")
        if left != 0:
            failures.append(f"asphalt recipe: expected the sand consumed, {left} left")

    # The control: a stick in the bucket's slot leaves the result empty.
    setup([("minecraft:sand", 4), ("minecraft:stick", 1), ("minecraft:gravel", 4)])
    place("minecraft:sand", [GRID["tl"], GRID["tm"], GRID["tr"], GRID["ml"]])
    place("minecraft:stick", [GRID["mm"]])
    place("minecraft:gravel", [GRID["mr"], GRID["bl"], GRID["bm"], GRID["br"]])
    got = result()
    print(f"stick control result -> {json.dumps(got)}")
    if got:
        failures.append(f"stick control: expected an empty result, got {got}")

    if failures:
        for failure in failures:
            print(f"FAIL: {failure}")
        return 1
    print("craft check: the jar asphalt recipe crafted 8, the stick control stayed empty")
    return 0


if __name__ == "__main__":
    sys.exit(main())
