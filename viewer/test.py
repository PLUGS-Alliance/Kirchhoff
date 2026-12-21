#!/usr/bin/env python3
"""Checks the viewer without a browser, in seconds.

    python3 viewer/test.py [DEVICE.json RESULTS_DIR]

It takes the micro-inverter if it is given nothing. Each line says what was compared with what.
"""

import copy
import json
import math
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True

import build  # noqa: E402
import model as model_of  # noqa: E402
import symbols  # noqa: E402

faults = []


def check(name, bad, note=""):
    """`bad` is a list of what is wrong. An empty one passes."""
    bad = list(bad)
    print(f"{'FAIL' if bad else 'pass'}  {name}{f' ({note})' if note else ''}", flush=True)
    for one in bad[:6]:
        print(f"        {one}")
    if len(bad) > 6:
        print(f"        and {len(bad) - 6} more")
    if bad:
        faults.append(name)


def skip(name, why):
    print(f"----  {name}: not run, as {why}", flush=True)


def read_back(page):
    """The model, out of the page's own text, as the browser reads it."""
    return json.loads(re.search(r'<script type="application/json" id="model">(.*?)</script>', page, re.S).group(1))


def whole(made, device):
    """What the page lacks of the device file: parts, nets, pins, and what joins what."""
    parts, nets = {p["ref"]: p for p in made["parts"]}, {n["name"] for n in made["nets"]}
    for ref, part in device["parts"].items():
        if ref not in parts:
            yield f"part {ref} is missing"
            continue
        shown = {p["name"]: p["net"] for p in parts[ref]["pins"]}
        for pin, net in part["pins"].items():
            if pin not in shown:
                yield f"pin {ref}.{pin} is missing"
            elif (shown[pin] or None) != (net or None):
                yield f"pin {ref}.{pin} joins {shown[pin]}, and the device file says {net}"
    for net in device["nets"]:
        if net["name"] not in nets:
            yield f"net {net['name']} is missing"


def on(p, a, b, e=1e-3):
    """Whether the point p lies on the line from a to b."""
    if not (min(a[0], b[0]) - e <= p[0] <= max(a[0], b[0]) + e and min(a[1], b[1]) - e <= p[1] <= max(a[1], b[1]) + e):
        return False
    return abs((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) <= e * max(1, math.dist(a, b))


def joined(made, device):
    """Follows the drawn wires and names, and compares what they join with the device file."""
    seen, places = {}, {}
    for block in made["sheet"]["blocks"]:
        lines, pins, tags = [], [], []
        for w in block["wires"]:
            lines += [(w["net"], (l[0], l[1]), (l[2], l[3])) for l in w["lines"]]
        for s in block["symbols"]:
            if s["ref"] in seen:
                yield f"{s['ref']} is drawn twice"
            seen[s["ref"]] = {}
            for name, net, x, y, _, _ in s["pins"]:
                seen[s["ref"]][name] = net
                if net:
                    pins.append((net, (x, y), f"{s['ref']}.{name}"))
        tags = [(t["net"], tuple(t["at"])) for t in block["tags"]]
        # Two nets may cross, and must not touch: no end of one lies on the other.
        for net, a, b in lines:
            for other, c, d in lines:
                if net != other and (on(a, c, d) or on(b, c, d)):
                    yield f"in {block['name']}, a wire of {net} touches one of {other}"
            for other, p, who in pins:
                if net != other and on(p, a, b):
                    yield f"in {block['name']}, a wire of {net} touches {who}, which is on {other}"
        for net in {p[0] for p in pins}:
            mine = [(a, b) for n, a, b in lines if n == net]
            nodes = [("pin", p, who) for n, p, who in pins if n == net] + [("tag", p, "") for n, p in tags if n == net]
            group = list(range(len(mine) + len(nodes)))

            def root(i):
                while group[i] != i:
                    i = group[i]
                return i
            for i, (a, b) in enumerate(mine):
                for j, (c, d) in enumerate(mine[:i]):
                    if on(a, c, d) or on(b, c, d) or on(c, a, b) or on(d, a, b):
                        group[root(i)] = root(j)
                for k, node in enumerate(nodes):
                    if on(node[1], a, b):
                        group[root(len(mine) + k)] = root(i)
            for k, one in enumerate(nodes):
                for m, two in enumerate(nodes[:k]):
                    if math.dist(one[1], two[1]) < 1e-3:
                        group[root(len(mine) + k)] = root(len(mine) + m)
            pieces = {}
            for k, node in enumerate(nodes):
                pieces.setdefault(root(len(mine) + k), []).append(node)
            for piece in pieces.values():
                named = any(n[0] == "tag" for n in piece)
                places.setdefault(net, []).append((named, [n[2] for n in piece if n[0] == "pin"], block["name"]))
    for net, pieces in places.items():
        if len(pieces) > 1:
            for named, who, where in pieces:
                if not named:
                    yield f"{', '.join(who)} on {net} in {where}: neither a wire nor a name joins them to the rest"
    for ref, part in device["parts"].items():
        if ref not in seen:
            yield f"{ref} is not in the schematic"
            continue
        for pin, net in part["pins"].items():
            if seen[ref].get(pin, "?") != (net or None):
                yield f"the schematic has {ref}.{pin} on {seen[ref].get(pin, 'nothing')}, and the device file on {net}"


def box_of(text):
    x, y, size, anchor, said = text[:5]
    w = symbols.wide(said, size)
    x0 = x if anchor == "l" else x - w if anchor == "r" else x - w / 2
    return x0, y - size * .36, x0 + w, y + size * .36


def collide(made, slack=.08):
    """Words, names of nets, symbols and wires that lie on one another in the schematic."""
    def meet(a, b):
        return a[0] + slack < b[2] and b[0] + slack < a[2] and a[1] + slack < b[3] and b[1] + slack < a[3]
    for block in made["sheet"]["blocks"]:
        things = []
        for s in block["symbols"]:
            things.append(("the body of", s["ref"], s["ref"], s["box"]))
            things += [("the words", t[4], s["ref"], box_of(t)) for t in s["texts"]]
        things += [("the name", t["net"], None, t["box"]) for t in block["tags"]]
        for i, a in enumerate(things):
            for b in things[:i]:
                if (a[2] is None or a[2] != b[2]) and meet(a[3], b[3]):
                    yield f"in {block['name']}, {a[0]} {a[1]} and {b[0]} {b[1]}"
                elif a[2] and a[2] == b[2] and a[0] == b[0] == "the words" and meet(a[3], b[3]):
                    yield f"in {block['name']}, the words {a[1]} and {b[1]} of {a[2]}"
            if not (a[3][0] >= 0 and a[3][1] >= 0 and a[3][2] <= block["w"] and a[3][3] <= block["h"]):
                yield f"in {block['name']}, {a[0]} {a[1]} stands outside the block"
            for w in block["wires"]:
                for l in w["lines"]:
                    if a[0] == "the name" and a[1] == w["net"]:
                        continue
                    if meet(a[3], (min(l[0], l[2]) - slack, min(l[1], l[3]) - slack, max(l[0], l[2]) + slack, max(l[1], l[3]) + slack)) and \
                            meet((a[3][0] + slack, a[3][1] + slack, a[3][2] - slack, a[3][3] - slack), (min(l[0], l[2]) - slack, min(l[1], l[3]) - slack, max(l[0], l[2]) + slack, max(l[1], l[3]) + slack)):
                        yield f"in {block['name']}, a wire of {w['net']} runs through {a[0]} {a[1]}"


def gerber(path):
    """What a Gerber file flashes, as (x, y, w, h), and what it draws, as (x0, y0, x1, y1, width)."""
    shapes, flashes, strokes, now, at = {}, [], [], None, (0, 0)
    for line in path.read_text().splitlines():
        if m := re.match(r"%ADD(\d+)([RC]),([\d.]+)(?:X([\d.]+))?\*%", line):
            shapes[m.group(1)] = (float(m.group(3)), float(m.group(4) or m.group(3)))
        elif m := re.match(r"D(\d\d+)\*", line):
            now = shapes[m.group(1)]
        elif m := re.match(r"(?:X(-?\d+))?(?:Y(-?\d+))?D0([123])\*", line):
            to = (int(m.group(1)) / 1e6 if m.group(1) else at[0], int(m.group(2)) / 1e6 if m.group(2) else at[1])
            if m.group(3) == "3":
                flashes.append((*to, *now))
            elif m.group(3) == "1":
                strokes.append((*at, *to, now[0]))
            at = to
    return flashes, strokes


def same(mine, theirs, what, e=2e-3, but=()):
    """Two lists of figures, in any order. Gives what is in one of them only. `but` holds boxes to leave out."""
    within = lambda row: any(b[0] < row[0] < b[2] and b[1] < row[1] < b[3] for b in but)
    near = {}
    for row in theirs:
        near.setdefault(tuple(round(v, 1) for v in row[:2]), []).append(list(row))
    for row in mine:
        x, y = round(row[0], 1), round(row[1], 1)
        for key in [(round(x + i / 10, 1), round(y + j / 10, 1)) for i in (0, -1, 1) for j in (0, -1, 1)]:
            hit = next((r for r in near.get(key, []) if all(abs(a - b) <= e for a, b in zip(r, row))), None)
            if hit:
                near[key].remove(hit)
                break
        else:
            if within(row):
                continue
            yield f"the viewer has a {what} at {[round(v, 3) for v in row]}, and the factory's files don't"
    for rows in near.values():
        for row in rows:
            if within(row):
                continue
            yield f"the factory's files have a {what} at {[round(v, 3) for v in row]}, and the viewer doesn't"


def factory(made, results):
    """The board on the page beside the files that go to the factory. They have y pointing up."""
    folder = results / "factory"
    board = made["board"]
    find = lambda end: next(iter(sorted(folder.glob("*" + end))), None) if folder.exists() else None
    if not board or not find("F_Mask.gbr"):
        skip("the board beside the factory's files", "there is no board, or no factory folder")
        return
    high = board["h"]
    pads = [(p, pad) for p in made["parts"] for pad in p.get("pads", [])]
    # A part that the device file has changed since the board was drawn has other pads now, so its place is left out.
    but = [(b[0] - 3, high - b[3] - 3, b[2] + 3, high - b[1] + 3) for p in made["parts"] if p["ref"] in made["changed"] and p.get("place") for b in [p["place"]["box"]]]
    left = f", without the places of {len(but)} parts that the device file has changed since" if but else ""
    mask, _ = gerber(find("F_Mask.gbr"))
    grown = mask[0][2] - next((pad[3] for _, pad in pads if abs(pad[1] - mask[0][0]) < .01 and abs(high - pad[2] - mask[0][1]) < .01), math.nan)
    turned = sum(1 for p in made["parts"] if p.get("place") and p["place"]["turn"] % 360)
    check("every pad stands where the solder mask opens, at its size", same([(x, high - y, w + grown, h + grown) for _, (_, x, y, w, h, *_) in pads], mask, "pad", but=but),
          f"{len(pads)} pads, {turned} of the parts turned, the mask {grown:.2f} mm larger{left}")
    for back, end in ((0, "F_Cu.gbr"), (1, "B_Cu.gbr")):
        flashes, strokes = gerber(find(end))
        mine = [((x0 + x1) / 2, high - (y0 + y1) / 2, x1 - x0, y1 - y0) for _, b, x0, y0, x1, y1 in board["plates"] if b == back]
        mine += [(x, high - y, w, h) for _, (_, x, y, w, h, hole, *_) in pads if hole or not back] + [(x, high - y, s, s) for _, x, y, s, _ in board["vias"]]
        drawn = [(x0, high - y0, x1, high - y1, w) for _, b, x0, y0, x1, y1, w in board["tracks"] if b == back]
        side = "back" if back else "front"
        check(f"the {side} copper is the copper in {end}", [*same(mine, flashes, "piece of copper", but=but), *same([ends(t) for t in drawn], [ends(t) for t in strokes], "track")], f"{len(mine)} plates, pads and vias, {len(drawn)} tracks{left}")
    holes, size, sizes = [], None, {}
    for line in find("PTH.drl").read_text().splitlines():
        if m := re.match(r"T(\d+)C([\d.]+)", line):
            sizes[m.group(1)] = float(m.group(2))
        elif m := re.fullmatch(r"T(\d+)", line):
            size = sizes.get(m.group(1))
        elif m := re.match(r"X(-?[\d.]+)Y(-?[\d.]+)", line):
            holes.append((float(m.group(1)), float(m.group(2)), size))
    mine = [(x, high - y, d) for _, x, y, _, d in board["vias"]] + [(pad[1], high - pad[2], pad[5]) for _, pad in pads if pad[5]]
    check("every hole is a hole of the drill file", same(mine, holes, "hole", but=but), f"{len(mine)} holes{left}")


def ends(track):
    """A track, with its ends in one order, as either end may come first."""
    a, b = sorted((track[:2], track[2:4]))
    return (*a, *b, track[4])


def nets_of_copper(made):
    """A pad joins the net that its own copper is on: each track's end on a pad has the pad's net."""
    board = made["board"]
    names = [n["name"] for n in made["nets"]]
    for p in made["parts"]:
        for k, x, y, w, h, hole, *_ in p.get("pads", []):
            net = p["pins"][k]["net"] if k >= 0 else None
            for n, back, x0, y0, x1, y1, _ in board["tracks"]:
                if (hole or not back) and any(abs(a - x) < w / 2 - .01 and abs(b - y) < h / 2 - .01 for a, b in ((x0, y0), (x1, y1))) and names[n] != net:
                    yield f"a track of {names[n]} ends on {p['ref']}.{p['pins'][k]['name']}, which is on {net}"


def figures(made, device_path, results):
    """Every figure on the page stands in the file that it names, and its limit there or in the device file."""
    numbers = lambda path: {round(float(v), 9) for v in re.findall(r"-?\d+(?:\.\d+)?(?:e-?\d+)?", path.read_text(encoding="utf-8"))}
    known = {}
    of_device = numbers(device_path) | numbers(ROOT / "rules.json") | numbers(ROOT / "requirements" / "limits" / "micro-inverter.json")
    for f in made["findings"]:
        src = f["src"]
        if src not in known:
            known[src] = numbers(results / src)
        if round(float(f["value"]), 9) not in known[src]:
            yield f"{f['station']}: {f['what']}: {f['value']} isn't in {src}"
        if f["limit"] is not None and round(float(f["limit"]), 9) not in known[src] | of_device:
            yield f"{f['station']}: {f['what']}: the limit {f['limit']} isn't in {src} nor in the device file"


def contrast():
    """The page's own text on its own grounds, in both themes. 4.5 to 1 is the least."""
    style = (HERE / "style.css").read_text(encoding="utf-8")
    themes = {"light": dict(re.findall(r"--([\w-]+):(#[0-9a-f]{6})", style[style.index(":root{"):style.index("@media")]))}
    dark = style[style.index(":root[data-theme=dark]{"):]
    themes["dark"] = {**themes["light"], **dict(re.findall(r"--([\w-]+):(#[0-9a-f]{6})", dark[:dark.index("}")]))}
    auto = style[style.index("@media"):style.index(":root[data-theme=dark]{")]
    if dict(re.findall(r"--([\w-]+):(#[0-9a-f]{6})", auto)) != dict(re.findall(r"--([\w-]+):(#[0-9a-f]{6})", dark[:dark.index("}")])):
        yield "the dark theme by the system's choice and by the reader's choice differ"

    def bright(h):
        v = [int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)]
        v = [x / 12.92 if x <= .04045 else ((x + .055) / 1.055) ** 2.4 for x in v]
        return .2126 * v[0] + .7152 * v[1] + .0722 * v[2]
    for theme, c in themes.items():
        for text, ground in [(t, g) for t in ("ink", "ink-muted", "link") for g in ("surface-100", "surface-200", "glow-soft")] + [("white", "button"), ("surface-100", "ink"), ("surface-200", "ink")]:
            a, b = sorted((bright(c[text]), bright(c[ground])))
            if (b + .05) / (a + .05) < 4.5:
                yield f"{theme}: {text} on {ground} is {(b + .05) / (a + .05):.2f} to 1"


def run(*args):
    return subprocess.run([sys.executable, str(HERE / "build.py"), *map(str, args)], capture_output=True, text=True)


def main():
    device_path = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "devices" / "micro-inverter.json").resolve()
    results = Path(sys.argv[2] if len(sys.argv) > 2 else ROOT / "results" / device_path.stem).resolve()
    device = json.loads(device_path.read_text(encoding="utf-8"))
    page, _ = build.make(device_path, results, commit="test")
    made = read_back(page)

    count = f"{len(device['parts'])} parts, {len(device['nets'])} nets, {sum(len(p['pins']) for p in device['parts'].values())} pins"
    check("the page has every part, net and pin of the device file", whole(made, device), count)
    check("the schematic joins what the device file joins", joined(made, device), f"{len(made['sheet']['blocks'])} blocks, followed wire by wire")
    check("nothing in the schematic lies on anything else", collide(made))
    placed = {p["ref"] for p in made["parts"] if p.get("place")}
    check("the page says which parts are not on the board", [r for r in device["parts"] if (r not in placed) != (r in made["off"])], f"{len(made['off'])} of them")
    factory(made, results)
    if made["board"] and not made["changed"]:
        check("each track ends on a pad of its own net", nets_of_copper(made))
    elif made["board"]:
        skip("each track ends on a pad of its own net", f"the device file has changed {len(made['changed'])} parts since the board was drawn")
    check("every figure is in the results", figures(made, device_path, results), f"{len(made['findings'])} figures of {len(made['stations'])} stations")
    for name, key, gone in (("scorecard.json", "scores", set()), ("materials.json", "materials", {"rows"})):
        if (results / name).exists():
            kept = {k: v for k, v in json.loads((results / name).read_text(encoding="utf-8")).items() if k not in gone}
            check(f"{key} on the page are those of the run", [k for k in kept if made[key].get(k) != kept[k]], name)
    if (results / "papers/box.json").exists():
        check("the box on the page is the one that papers/build.py drew", [] if made["papers"]["box"] == json.loads((results / "papers/box.json").read_text(encoding="utf-8")) else ["box.json"])
    check("no figure names a part or net that isn't there", [f"{f['what']}: {o}" for f in made["findings"] for o in f["on"]
          if o != "device" and o.split(":", 1)[1] not in ({p["ref"] for p in made["parts"]} if o.startswith("part:") else {n["name"] for n in made["nets"]})])
    outside = re.sub(r'<script type="application/json".*?</script>', "", page, flags=re.S)
    check("the page asks the network for nothing", re.findall(r'(?:src|href)="(?:https?:)?//[^"]*"|@import[^;]*|url\((?!data:)[^)]*\)|\bfetch\([^)]*\)|XMLHttpRequest|WebSocket', outside))
    check("the page's text reads at 4.5 to 1 or better in both themes", contrast())
    check("the page is under 3 MB", [] if len(page.encode()) < 3e6 else [f"{len(page.encode())} bytes"], f"{len(page.encode()) / 1e6:.2f} MB")
    check("there is no home path and no address of a person on the page", re.findall(r"/home/\w+|/Users/\w+|[\w.]+@[\w.]+\.\w{2,}", page))

    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        out, dev, res = tmp / "page.html", tmp / device_path.name, tmp / "results"
        shutil.copy(device_path, dev)
        res.mkdir()
        for name in ("board.jsonl", "verdicts.txt", "trip.json", "circuit.json", "firmware.json", "worst-island.json", "findings.json"):
            if (results / name).exists():
                shutil.copy(results / name, res / name)
        first, second = run(dev, res, out), tmp / "again.html"
        run(dev, res, second)
        check("the same inputs give the same bytes", [first.stderr[-400:]] if first.returncode else [] if out.read_bytes() == second.read_bytes() else ["the two pages differ"])
        check("--check passes a page that is in step", [] if run("--check", dev, res, out).returncode == 0 else [run("--check", dev, res, out).stdout])

        newer = copy.deepcopy(device)
        ref, part = next((r, p) for r, p in newer["parts"].items() if p.get("ohms"))
        part["value"] = part["ohms"] = "123 kohm"
        dev.write_text(json.dumps(newer, indent=1), encoding="utf-8")
        check("--check catches a changed device file", [] if run("--check", dev, res, out).returncode == 1 else [f"{ref} was changed, and it said nothing"])
        dev.write_bytes(device_path.read_bytes())
        out.write_text(out.read_text(encoding="utf-8").replace("<h1>", "<h1> "), encoding="utf-8")
        check("--check catches a page that was changed by hand", [] if run("--check", dev, res, out).returncode == 1 else ["it said nothing"])

        # Another device: a part of a type that the viewer has never seen, on a net that it has never seen.
        net = device["nets"][0]
        nets = [n["name"] for n in device["nets"]]
        newer = copy.deepcopy(device)
        newer["types"]["odd-thing"] = {"part": "ODD-1", "maker": "Nobody", "land": "odd", "pins": [{"pin": str(i), "name": n, "role": "passive"} for i, n in enumerate(("IN", "OUT", "TEST"), 1)]}
        newer["parts"]["ZZ9"] = {"type": "odd-thing", "value": "odd", "pins": {"IN": nets[0], "OUT": "ODDNET", "TEST": None}}
        newer["parts"]["R999"] = {**next(p for p in device["parts"].values() if p.get("ohms")), "pins": {"1": "ODDNET", "2": nets[1]}}
        newer["nets"].append({"name": "ODDNET", "kind": net["kind"]})
        dev.write_text(json.dumps(newer, indent=1), encoding="utf-8")
        odd = read_back(build.make(dev, res, commit="test")[0])
        check("a part and a net that nobody has seen come through", [*whole(odd, newer), *joined(odd, newer), *collide(odd), *([] if {"ZZ9", "R999"} <= set(odd["off"]) else ["they aren't in the list of parts that are not on the board"])])

        bare = read_back(build.make(dev, res, sheets=tmp / "none", commit="test")[0])
        check("a device with no hints for its schematic still gets one", [*whole(bare, newer), *joined(bare, newer)], f"{len(bare['sheet']['blocks'])} blocks, placed by what they join")
        check("and nothing in it lies on anything else", collide(bare))

        fewer = copy.deepcopy(device)
        gone = list(fewer["parts"])[-12:]
        for r in gone:
            del fewer["parts"][r]
        dev.write_text(json.dumps(fewer, indent=1), encoding="utf-8")
        small = read_back(build.make(dev, res, commit="test")[0])
        check("a device with fewer parts comes through", [*whole(small, fewer), *joined(small, fewer)], f"without {' '.join(gone)}")

        dev.write_bytes(device_path.read_bytes())
        (tmp / "empty").mkdir()
        early = read_back(build.make(dev, tmp / "empty", commit="test")[0])
        check("a device with no board and no results comes through", [*whole(early, device), *joined(early, device), *(["it has a board"] if early["board"] else []),
              *(f"{r['station']} says {r['verdict']}" for r in early["stations"] if r["verdict"] != "not run"), *([] if len(early["off"]) == len(device["parts"]) else ["it doesn't say that no part is placed"])])

        shutil.copy(HERE / "fixtures" / "findings.json", res / "findings.json")
        made_up = json.loads((HERE / "fixtures" / "findings.json").read_text(encoding="utf-8"))
        more = read_back(build.make(dev, res, commit="test")[0])
        stations, bad = {r["station"]: r for r in more["stations"]}, []
        for station in made_up["stations"]:
            if stations.get(station["station"], {}).get("verdict") != station["verdict"]:
                bad.append(f"{station['station']} isn't shown as {station['verdict']}")
            for f in station.get("findings", []):
                if not any(g["station"] == station["station"] and g["value"] == f["value"] and g["limit"] == f.get("limit") and g["sense"] == f.get("sense", "at most") for g in more["findings"]):
                    bad.append(f"{f['what']} isn't shown")
        if more["findings"][0]["station"] != "fixture-surge" or more["findings"][0]["share"] < 1.9:
            bad.append("the figure past its limit doesn't come first")
        check("findings.json is shown as the rest is (made-up figures, from fixtures/)", bad, f"{len(made_up['stations'])} stations")

    print(f"{len(faults)} of the checks fail" if faults else "all of the checks pass")
    sys.exit(1 if faults else 0)


if __name__ == "__main__":
    main()
