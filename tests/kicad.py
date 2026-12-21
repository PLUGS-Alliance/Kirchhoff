#!/usr/bin/env python3
"""Has KiCad 10 read released boards back, and compares them with what was checked. Then KiCad checks them by its own rules.

    python3 tests/kicad.py SERVER [BOARDS]

It looks both ways. A board that the server releases has to be clean to KiCad, and a track that the server refuses for
its distance has to be a fault to KiCad too. If it isn't, that is a false alarm.

It needs Docker and the image kicad/kicad:10.0.9-full, which gets no network. Besides the example, it makes BOARDS
variants (default 40) with random moves that the server accepts.
"""

import json
import pathlib
import random
import re
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from client import Refused, Server  # noqa: E402

# The example's calls: the example of record, which //example:switched_load draws too.
EXAMPLE = HERE.parent / "server_tests" / "given" / "example.json"

IMAGE = "kicad/kicad:10.0.9-full"
# KiCad has no library for footprints that the board file itself defines, and it says so.
EXPECTED = {"lib_footprint_issues"}
# What KiCad calls copper that is too close to other copper or to the edge.
DISTANCES = {"clearance", "creepage", "copper_edge_clearance", "shorting_items", "tracks_crossing"}
EDGES = 15


def docker(folder, *command):
    return subprocess.run(
        ["docker", "run", "--rm", "--network", "none", "-v", f"{folder}:/w", "-v", f"{HERE}:/t:ro", IMAGE, *command],
        capture_output=True, text=True, check=False,
    )


def draw(call):
    """Draws the example board, one call at a time: each call of the example of record, in order."""
    for tool, args in json.loads(EXAMPLE.read_text()):
        call(tool, **args)


def claims(server):
    """What the server says that it checked, with the pieces of one track put together."""
    found = {}
    for line in server.call("copper").splitlines()[1:]:
        row = json.loads(line)
        nm = {key: [round(value * 1_000_000) for value in row[key]] for key in ("box", "core", "inner")}
        # A pad's name has its pin's name after the number, and two pads can share a pin.
        name = row["item"].split(" on ")[0].split(" (")[0]
        key = (name, tuple(nm["box"])) if name.startswith("pad") else name
        one = found.setdefault(key, dict(item=name, net=row["net"], front=row["front"], back=row["back"],
                                         box=nm["box"], pieces=[], inner=[]))
        one["box"] = [f(a, b) for f, a, b in zip((min, min, max, max), one["box"], nm["box"])]
        slant = [round(value * 1_000_000) for value in row["slant"]] if "slant" in row else None
        one["pieces"].append((nm["core"], round(row["radius"] * 1_000_000), slant))
        one["inner"].append(nm["inner"])
    return list(found.values())


def vary(rng, call):
    """Replays the example with each length moved a little. A move that is refused is drawn unmoved instead.

    Most variants still end with a fault, and then the server doesn't release them. Whether it is right to is for
    the score sets in server_tests/ to say, because a board that isn't released has no file for KiCad to read."""
    moved = []

    def wobbled(tool, /, **args):
        if tool in ("add_plate", "add_track", "place_part") and rng.random() < 0.5:
            tried = dict(args)
            for key in ("x0", "y0", "x1", "y1"):
                if key in args and tool == "add_plate":
                    tried[key] = round(args[key] + rng.uniform(-1.2, 1.2), 3)
            if tool == "add_track":
                tried["width"] = round(args["width"] + rng.randrange(-100, 400) * 0.002, 3)
                if rng.random() < 0.3:
                    tried["side"] = "back"
            if tool == "place_part":
                tried["x"] = round(args["x"] + rng.uniform(-0.1, 0.1), 3)
                tried["y"] = round(args["y"] + rng.uniform(-0.1, 0.1), 3)
            try:
                said = call(tool, **tried)
                moved.append(tool)
                return said
            except Refused:
                pass
        return call(tool, **args)

    return wobbled, moved


def shapes(rng, call):
    """A board with every shape that the tool can draw: each kind of pad at each turn, and tracks at 45 degrees."""
    call("new_board", name="shapes", width=100, height=100)
    call("add_net", name="GND", kind="low")
    call("set_level", net="GND", min_v=0, max_v=0, why="the reference")
    call("define_device", name="two", source="test", pins=[dict(number=n, role="passive") for n in "12"])
    call("add_plate", net="GND", x0=2, y0=2, x1=98, y1=98, side="back")
    for k in range(64):
        w, h = (round(rng.uniform(0.4, 2), 6) for _ in range(2))
        least = min(w, h)
        pad = dict(w=w, h=h)
        if k % 4 == 1:
            pad["radius"] = round(rng.uniform(0.01, 0.49) * least, 6)
        if k % 4 == 2:
            pad["round"] = True
        if k % 4 == 3:
            pad.update(h=w, round=True)
        # A pad turned by a quarter ends up elsewhere, so the track's ends are worked out here, as KiCad turns things.
        far = round(rng.uniform(2, 4), 6)
        call("define_footprint", name=f"f{k}", pads=[
            dict(pin="1", x=0, y=0, **pad), dict(pin="2", x=far, y=far, **pad)])
        call("add_part", name=f"P{k}", device="two", footprint=f"f{k}", pins={"1": "GND", "2": "GND"})
        x, y = 8 + k % 8 * 12 + rng.randrange(1000) / 1000, 8 + k // 8 * 12 + rng.randrange(1000) / 1000
        turns = k // 4 % 4
        call("place_part", part=f"P{k}", x=round(x, 6), y=round(y, 6), turn=turns * 90)
        dx, dy = [(1, 1), (1, -1), (-1, -1), (-1, 1)][turns]
        ends = dict(x0=round(x, 6), y0=round(y, 6), x1=round(x + dx * far, 6), y1=round(y + dy * far, 6))
        call("add_track", net="GND", width=round(rng.randrange(100, 400) * 0.002, 3), **ends)
        call("add_via", net="GND", x=ends["x0"], y=ends["y0"], size=0.6, drill=0.3)


def borders(rng, server, wanted):
    """Random tracks on the finished example, each where the server just refuses it and 0.01 mm on, where it doesn't."""
    nets = ["LIVE_IN", "LIVE_FUSED", "LOAD", "NEUTRAL", "EARTH", "V5", "GND", "CTRL", "GATE", "COIL_LOW"]

    def fits(net, side, width, ends):
        try:
            said = server.call("add_track", net=net, side=side, width=width, **ends)
        except Refused as fault:
            return False if re.match("Refused: (spacing|edge):", str(fault)) else None
        server.call("remove", id=re.search(r"track\d+", said).group())
        return True

    found, tries = [], 0
    while len(found) < wanted:
        tries += 1
        assert tries < 100 * wanted, "the server never refuses a track, or never takes one"
        net, side, width = rng.choice(nets), rng.choice(["front", "front", "back"]), rng.randrange(2, 20) / 10
        (dx, dy), long = rng.choice([(1, 0), (0, 1), (1, 1), (1, -1)]), rng.randrange(200, 1000)
        along = rng.choice([(1, 0), (0, 1)])
        # Places are in hundredths of a millimetre.
        x, y = rng.randrange(500, 7000), rng.randrange(500, 5500)

        def at(step):
            x0, y0 = x + along[0] * step, y + along[1] * step
            return dict(x0=x0 / 100, y0=y0 / 100, x1=(x0 + dx * long) / 100, y1=(y0 + dy * long) / 100)

        low, high = 0, rng.choice([-1, 1]) * rng.randrange(200, 2500)
        if fits(net, side, width, at(low)) is not False or fits(net, side, width, at(high)) is not True:
            continue
        while abs(high - low) > 1:
            middle = (low + high) // 2 if high > low else -((-low - high) // 2)
            if fits(net, side, width, at(middle)):
                high = middle
            else:
                low = middle
        for step, taken in ((low, False), (high, True)):
            ends = at(step)
            found.append((taken, dx != 0 and dy != 0, f"{net} {side} {width} mm wide, {ends}",
                          f'\t(segment (start {ends["x0"]} {ends["y0"]}) (end {ends["x1"]} {ends["y1"]}) (width {width}) '
                          f'(layer "{"F" if side == "front" else "B"}.Cu") (net "{net}"))\n'))
    return found


def plant(text, pattern, new):
    changed, count = re.subn(pattern, new, text, count=1)
    assert count == 1, pattern
    return changed


def main():
    binary = sys.argv[1]
    wanted = int(sys.argv[2]) if len(sys.argv) > 2 else 40
    rng = random.Random(7)
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        folder.chmod(0o777)
        jobs, all_claims, moves, tries = [], [], 0, 0
        while len(jobs) < wanted + 2:
            name = f"b{len(jobs)}"
            log = folder / f"{name}.jsonl"
            log.unlink(missing_ok=True)
            with Server(binary, log) as server:
                call, moved = (vary(rng, server.call)) if len(jobs) > 1 else (server.call, [])
                tries += 1 if len(jobs) > 1 else 0
                try:
                    if len(jobs) == 1:
                        shapes(rng, call)
                    else:
                        draw(call)
                    server.call("release")
                except Refused:
                    if len(jobs) < 2:
                        raise
                    continue
                moves += len(moved)
                all_claims.append(claims(server))
                jobs.append(dict(board=f"/w/{name}.kicad_pcb", claims=all_claims[-1]))
        print(f"{len(jobs)} boards released: the example, one of every shape, and {wanted} of {tries} random variants, with {moves} moved items")

        # What KiCad reads is what was checked.
        (folder / "jobs.json").write_text(json.dumps(jobs))
        result = docker(folder, "python3", "-I", "/t/kicad_read.py", "/w/jobs.json")
        line = [line for line in result.stdout.splitlines() if line.startswith("RESULT ")]
        if not line:
            sys.exit(f"FAIL KiCad read nothing: {result.stdout}{result.stderr}")
        count = 0
        for job, rows, seen in zip(jobs, all_claims, json.loads(line[0][7:])):
            for item in seen["items"]:
                # KiCad's polygon stays within 100 nm of a curve.
                if not item.get("covers") or item["past"] > 2 or item["short"] > 300:
                    sys.exit(f"FAIL {job['board']}: KiCad sees {item}, and nothing like it was checked")
            if sorted(row["item"] for row in rows) != sorted(item["match"] for item in seen["items"]):
                sys.exit(f"FAIL {job['board']}: KiCad and the server have different items")
            count += len(rows)
        print(f"ok   KiCad reads back the same {count} pads and pieces of copper, with the same nets, faces and shapes")

        def faults(board):
            report = folder / "drc.json"
            report.unlink(missing_ok=True)
            result = docker(folder, "kicad-cli", "pcb", "drc", "--severity-all", "--format", "json",
                            "-o", "/w/drc.json", board)
            if not report.exists():
                sys.exit(f"FAIL KiCad made no report: {result.stdout}{result.stderr}")
            found = json.loads(report.read_text())
            return [v["type"] for v in found["violations"] + found["unconnected_items"] if v["type"] not in EXPECTED]

        for job in jobs:
            found = faults(job["board"])
            if found:
                sys.exit(f"FAIL {job['board']}: KiCad finds {found}")
        print(f"ok   KiCad's own rule check finds no fault in the {len(jobs)} boards")

        # KiCad does apply these rules: it finds a fault that we plant in the file.
        text = (folder / "b0.kicad_pcb").read_text()
        for ending in ("kicad_dru", "kicad_pro"):
            (folder / f"p.{ending}").write_text((folder / f"b0.{ending}").read_text())
        planted = [
            ("live 2.99 mm from neutral", "clearance", r"\(start 7\.5 5\) \(end 12\.5 35\.5\)", "(start 7.5 5) (end 14.03 35.5)"),
            ("low 5.99 mm from live", "clearance", r"\(start 12 48\.45\) \(end 55 48\.45\) \(width 0\.5\)",
             "(start 12 41.74) (end 55 41.74) (width 0.5)"),
            ("low on the back under neutral", "creepage", r"\(start 12 53\.53\) \(end 32 53\.53\) \(width 0\.5\) \(layer \"F\.Cu\"\)",
             '(start 12 13) (end 32 13) (width 0.5) (layer "B.Cu")'),
            ("live 2.99 mm from the edge", "copper_edge_clearance", r"\(start 7\.5 5\) \(end 12\.5 35\.5\)",
             "(start 2.99 5) (end 12.5 35.5)"),
            ("a track taken away", "unconnected_items", r"\t\(segment \(start 12 50\.99\).*\n", ""),
        ]
        for name, kind, pattern, new in planted:
            (folder / "p.kicad_pcb").write_text(plant(text, pattern, new))
            found = faults("/w/p.kicad_pcb")
            if kind not in found:
                sys.exit(f"FAIL KiCad doesn't find {name}: {found}")
            print(f"ok   KiCad finds {name}")

        # Where the server says no, KiCad has to say no as well.
        with Server(binary, folder / "b0.jsonl") as server:
            cases = borders(rng, server, 2 * EDGES)
        misses, alarms = [], []
        for taken, slanted, name, segment in cases:
            first = text.index("\t(segment ")
            (folder / "p.kicad_pcb").write_text(text[:first] + segment + text[first:])
            found = DISTANCES & set(faults("/w/p.kicad_pcb"))
            if taken and found:
                misses.append(f"{name}: {sorted(found)}")
            if not taken and not found:
                alarms.append(f"{name}{' (at 45 degrees)' if slanted else ''}")
        bad = [f"miss         the server takes what KiCad refuses: {name}" for name in misses]
        print("\n".join(bad + [f"false alarm  the server refuses what KiCad takes: {name}" for name in alarms]))
        print(f"{EDGES} tracks that the server refuses and {EDGES} that it takes, 0.01 mm apart: KiCad differs on "
              f"{len(alarms)} and {len(misses)}, score "
              f"{max(0, 1 - len(misses) / (EDGES - len(alarms) + len(misses)) - len(alarms) / (EDGES - len(misses) + len(alarms))):.3f}")
        sys.exit(1 if misses else 0)


if __name__ == "__main__":
    main()
