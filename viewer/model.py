"""Reads the device file and what the stations gave for it, and works the page's model out of them.

Nothing here knows a part of the device by its name. Every figure is copied from a file, never worked out again, apart from
the share of a limit that is used and the sums that are named so.
"""

import json
import re
from pathlib import Path

import sheet

# The viewer's facts: what a kind of part, a net, a pin and a mark are called, and the figures that it reads out of
# verdicts.txt. The Rattle port in viewer_build/ reads the same file.
FACTS = json.loads((Path(__file__).resolve().parent / "viewer.json").read_text(encoding="utf-8"))
KINDS = {k: tuple(v) for k, v in FACTS["kinds"].items()}
NET_KINDS = {k: tuple(v) for k, v in FACTS["net_kinds"].items()}
ROLES = FACTS["roles"]
MARKS = FACTS["marks"]
STATIONS = {k: v for k, v in FACTS["stations"].items() if k != "about"}     # used where twin/README.md can't be read
LENGTHS = FACTS["lengths"]
SHAPES = FACTS["shapes"]
READS = FACTS["figures"]


def mm(text):
    amount, unit = text.split()
    return round(float(amount) * LENGTHS[unit], 6)


def nice(text):
    """A text of the device file with the usual signs for its units."""
    for ugly, sign in FACTS["signs"]:
        text = re.sub(rf"(?<![A-Za-z]){ugly}\b", sign, text)
    micro = FACTS["micro"]
    return re.sub(rf"(?<=\d ){micro['from']}(?=({'|'.join(micro['units'])})\b)", micro["to"], text)


def number(text):
    value = float(text)
    return int(value) if value == int(value) else value


def letters(ref):
    return re.match(r"[A-Za-z]*", ref).group().upper()


def kind_of(ref, name):
    word = letters(ref)
    while word and word not in KINDS:
        word = word[:-1]
    sym, says, does = KINDS.get(word, tuple(FACTS["other_kind"]))
    low = name.lower()
    for row in FACTS["named"]["rows"]:
        if row.get("sym", sym) != sym or row.get("letters", word) != word:
            continue
        if row["word"] in (re.split(r"[^a-z]", low) if row.get("whole") else low):
            told = row["is"]
            return told[0] or sym, told[1] or says, told[2] or does
    return sym, says, does


def shape_of(sym, land, name, height, box):
    """The simple solid that stands for a part in the 3D view."""
    land, name = land.lower(), name.lower()
    w, d = box[2] - box[0], box[3] - box[1]
    if sym == "capacitor" and ("radial" in land or "bulk" in name) and abs(w - d) < SHAPES["square_within"]:
        return "can"
    if "axial" in land or sym == "fuse" and height > SHAPES["glass_fuse_over"]:
        return "rod-glass" if sym == "fuse" else "rod"
    if sym == "varistor" or land.startswith("disc"):
        return "disc"
    if sym == "choke":
        return "ring"
    if sym == "transformer":
        return "core"
    if sym == "coil":
        return "drum" if height > SHAPES["drum_over"] else "chip2"
    if sym == "connector":
        return "pins" if "header" in land or "header" in name else "terminal"
    if sym == "crystal":
        return "metal"
    if sym == "relay":
        return "box"
    if sym in ("transistor", "chip", "diode") and height <= SHAPES["case_at_most"]:
        return "case"
    if sym == "chip":
        return "module"
    if sym == "capacitor" and height > SHAPES["film_over"]:
        return "film"
    if sym in ("resistor", "capacitor", "led", "thermistor", "fuse"):
        return "chip2"
    return "box"


def read_lines(path):
    edits = []
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        if line.strip():
            edits.append(json.loads(line))
    return edits


def replay(edits):
    """The board after every edit: where parts stand, and the copper in the order in which it was drawn."""
    board = {"places": {}, "copper": [], "parts": {}, "w": 0, "h": 0, "name": ""}
    made = 0
    todo = list(reversed(edits))
    while todo:
        edit = todo.pop()
        tool, args = edit["tool"], edit["args"]
        if tool == "edits":
            todo.extend(reversed(args["edits"]))
        elif tool == "new_board":
            board.update(w=args["width"], h=args["height"], name=args["name"], places={}, copper=[], parts={})
        elif tool == "add_part":
            board["parts"][args["name"]] = {"type": args["device"], "value": args.get("value", ""), "pins": dict(args["pins"])}
        elif tool == "connect":
            board["parts"][args["part"]]["pins"][args["pin"]] = args["net"]
        elif tool == "place_part":
            board["places"][args["part"]] = (args["x"], args["y"], int(args.get("turn", 0)))
        elif tool in ("add_plate", "add_track", "add_via"):
            made += 1
            board["copper"].append((tool[4:], f"{tool[4:]}{made}", args))
        elif tool == "remove":
            board["places"].pop(args["id"], None)
            board["copper"] = [c for c in board["copper"] if c[1] != args["id"]]
    return board


def turn(x, y, degrees):
    """The turn that drawing/src/design.rs makes: anticlockwise, with y pointing down."""
    for _ in range(degrees // 90 % 4):
        x, y = y, -x
    return (round(x, 6) + 0.0, round(y, 6) + 0.0)


# ---- the stations ----

class Findings:
    def __init__(self, parts, nets):
        self.parts, self.nets, self.rows = set(parts), set(nets), []

    def add(self, station, on, what, value, limit=None, unit="", sense="at most", holds=None, note="", mark="", src=""):
        value, limit = number(value), None if limit is None else number(limit)
        if limit is not None and holds is None:
            holds = value <= limit if sense == "at most" else value >= limit
        share = None
        if limit is not None:
            top, low = (value, limit) if sense == "at most" else (limit, value)
            share = round(top / low, 4) if low > 0 and top >= 0 else (0 if holds else 1)
            # All of them, none of them, three of something: such a check holds or it doesn't, and "100 % of its limit" would look like a near miss.
            if holds and (limit == 0 or sense == "at least" and (limit == 100 and unit == "%" or unit == "" and limit == int(limit))):
                share = None
        row = {"station": station, "on": list(on) or ["device"], "what": what, "value": value, "limit": limit, "unit": nice("1 " + unit)[2:] if unit else "",
               "sense": sense, "holds": holds, "share": share, "note": note, "mark": mark, "src": src}
        same = ("station", "on", "what", "value", "limit", "unit")
        if not any(all(row[k] == old[k] for k in same) for old in self.rows):
            self.rows.append(row)

    def known(self, *refs):
        return [f"part:{r}" for r in refs if r in self.parts]


def sections(text):
    """verdicts.txt, cut at its headings. What stands after the last station is the carry's own summary."""
    out, name, head = {}, None, READS["heading"]
    for line in text.splitlines():
        if line.startswith(head):
            name = line[len(head):].strip()
            out[name] = []
        elif name and re.match(READS["end"], line):
            name = None
        elif name is not None:
            out[name].append(line.rstrip())
    return {k: [l for l in v if l.strip()] for k, v in out.items()}


def verdict_of(lines):
    words = [m.group() for l in lines for m in [re.search(READS["verdict"], l)] if m and not l.startswith("  ")]
    return "fail" if "FAIL" in words else "pass" if words else "not run"


def line_after(lines, word="PASS"):
    for l in lines:
        m = re.match(READS["said"], l)
        if m and m.group(2):
            said = m.group(2).rstrip(".")
            return said[0].upper() + said[1:] + "."
    return ""


def read_stations(device, results, parts, nets, asks, inputs):
    found = Findings([p["ref"] for p in parts], [n["name"] for n in nets])
    path = results / FACTS["verdicts"]
    cut = sections(inputs.text(path)) if path.exists() else {}
    stations = {name: {"station": name, "asks": ask, "verdict": "not run", "says": "", "lines": []} for name, ask in asks.items()}

    def limit(key):
        """A limit that the device file states, such as rules.island, as an amount and a unit."""
        at = device
        for step in key.split("."):
            at = at.get(step) if isinstance(at, dict) else None
        if not at:
            return None
        amount = at[0] if isinstance(at, list) else at
        return amount.split()[0], amount.split()[1]

    def pin_roles(*roles):
        return [p["ref"] for p in parts if p["sym"] == "connector" and any(pin["role"] in roles for pin in p["pins"])]

    live = [n["name"] for n in nets if n["kind"] == "live"]
    mains = [r for r in pin_roles("power_out") if any(pin["net"] in live for p in parts if p["ref"] == r for pin in p["pins"])]
    at_mains = found.known(*mains) + [f"net:{pin['net']}" for p in parts if p["ref"] in mains for pin in p["pins"] if pin["net"] in live]
    brains = [p["ref"] for p in parts if p["what"] == FACTS["brains"]]
    cores = [p["ref"] for p in parts if p["sym"] == "transformer"]

    for name, lines in cut.items():
        base = name if name in stations or "-" not in name else name.split("-")[0]
        if base in stations and base != name and stations[base]["lines"]:      # a second look at a station, such as heat-answer
            station = stations[base]
            station["lines"] += lines
            if verdict_of(lines) == "fail":
                station["verdict"] = "fail"
        else:
            station = stations.setdefault(name, {"station": name, "asks": "", "verdict": "not run", "says": "", "lines": []})
            station.update(verdict=verdict_of(lines), says=line_after(lines), lines=list(lines))
        where, src = station["station"], FACTS["verdicts"]
        text = "\n".join(lines)

        # "<what> is 6.075 mm, and has to be 6.000"
        for m in re.finditer(READS["has_to_be"], text, re.M):
            what = m.group(1)[0].upper() + m.group(1)[1:]
            found.add(where, ["device"], what, m.group(2), m.group(4), m.group(3), "at least", src=src)

        heat = READS["heat"]
        if where == heat["station"] and name == heat["station"]:
            rows, case = {}, ""
            for l in lines:
                m = re.match(heat["case"], l)
                if m:
                    case = m.group(1)
                m = re.match(heat["part"], l)
                if m:
                    rows.setdefault(m.group(1), []).append((float(m.group(3)), m.group(3), m.group(4), m.group(2), case))
                m = re.search(heat["board"], l)
                if m:
                    rows.setdefault(" board", []).append((float(m.group(1)), m.group(1), None, "", case))
            for ref, cases in rows.items():
                cases.sort(key=lambda c: -c[0])
                worst, rest = cases[0], cases[1:]
                note = heat["goes_in"].format(worst[3]) if worst[3] else ""
                if worst[4]:
                    note += heat["with"].format(worst[4])
                for other in rest:
                    note += heat["other"].format(other[4], other[1])
                if ref == " board":
                    most = limit(heat["board_key"])
                    found.add(where, ["device"], heat["board_what"], worst[1], most and most[0], heat["unit"], note=note.strip(), src=src)
                elif ref in found.parts:
                    found.add(where, [f"part:{ref}"], heat["part_what"], worst[1], worst[2], heat["unit"], note=note.strip(), src=src)

        for m in re.finditer(READS["stands"]["pattern"], text, re.M):
            run, many, ref, value, most, unit = m.groups()
            found.add(where, found.known(ref), FACTS["by_unit"].get(unit, FACTS["by_unit_else"]), value, most, unit,
                      note=READS["stands"]["note"].format(run, many), src=src)
        laws = READS["laws"]
        for row in laws["rows"]:
            pattern, what, key = row["pattern"], row["what"], row["key"]
            hits = [(float(m.group(1)), m) for m in re.finditer(pattern, text)]
            if hits and limit(key):
                m = max(hits, key=lambda h: h[0])[1]
                ref = m.group(2) if m.re.groups > 1 else None
                found.add(where, found.known(ref) if ref else ["device"], what, m.group(1), limit(key)[0], laws["unit"],
                          note=laws["note"], src=src)
        row = READS["distortion"]
        m = re.search(row["pattern"], text)
        if m:
            found.add(where, at_mains, row["what"], m.group(1), m.group(2), row["unit"], note=row["note"], src=src)
        row = READS["lives"]
        m = re.search(row["pattern"], text)
        if m:
            found.add(where, at_mains, row["what"], m.group(1), m.group(2), row["unit"], note=row["note"], src=src)
        row = READS["sent"]
        m = re.search(row["pattern"], text)
        if m:
            found.add(where, at_mains, row["what"], m.group(1), None, row["unit"], note=row["note"].format(*m.groups()), src=src)

        trip = READS["trip"]
        if where == trip["station"] and name == trip["station"]:
            row = trip["islands"]
            m = re.search(row["pattern"], text)
            if m:
                found.add(where, at_mains, row["what"], m.group(2), m.group(3), row["unit"], note=row["note"].format(*m.groups()), src=src)
            row = trip["distortion"]
            m = re.search(row["pattern"], text)
            if m and limit(row["key"]):
                found.add(where, at_mains, row["what"], m.group(1), limit(row["key"])[0], row["unit"], src=src)
            groups = trip["groups"]
            for group, key in groups["rows"]:
                m = re.search(groups["pattern"].replace("{group}", group), text)
                most = limit(key)
                if m and most:
                    most_ms = float(most[0]) * (1000 if most[1] == "s" else 1)
                    found.add(where, at_mains, groups["what"].replace("{group}", group), m.group(2), most_ms, groups["unit"],
                              note=groups["note"].format(*m.groups()), src=src)
            row = trip["tick"]
            m = re.search(row["pattern"], text)
            if m and limit(row["busy"]) and limit(row["tick"]):
                most = float(limit(row["tick"])[0]) * float(limit(row["busy"])[0]) / 100
                found.add(where, found.known(*brains), row["what"], m.group(1), most, row["unit"], src=src)

        firmware = READS["firmware"]
        if where == firmware["station"] and name == firmware["station"]:
            row = firmware["tick"]
            m = re.search(row["pattern"], text)
            if m:
                found.add(where, found.known(*brains), row["what"], m.group(1), m.group(2), row["unit"], src=src)
            row = firmware["wait"]
            m = re.search(row["pattern"], text)
            if m and limit(row["key"]):
                found.add(where, found.known(*brains), row["what"], m.group(1), limit(row["key"])[0], row["unit"], "at least", src=src)
            row = firmware["faults"]
            hits = [(float(m.group(2)), m) for m in re.finditer(row["pattern"], text, re.M)]
            if hits:
                m = max(hits, key=lambda h: h[0])[1]
                found.add(where, found.known(*cores), row["what"], m.group(2), m.group(3), row["unit"],
                          note=row["note"].replace("{n}", str(len(hits))).format(m.group(1).strip()), src=src)
            row = firmware["stacks"]
            hits = [(int(m.group(2)) / int(m.group(3)), m) for m in re.finditer(row["pattern"], text)]
            if hits:
                m = max(hits, key=lambda h: h[0])[1]
                found.add(where, found.known(*brains), row["what"].format(m.group(1)), m.group(2), m.group(3), row["unit"], note=row["note"], src=src)

    notes = {}
    widths = READS["widths"]
    board_lines = cut.get(widths["station"], [])
    for l in board_lines:
        m = re.match(widths["pattern"], l)
        if m:
            words = m.group(1).split()
            notes = {n: number(w) for n, w in zip(words[::2], words[1::2]) if n in found.nets}

    # A sentence of our own where the verdict's line says little.
    def say(name, pattern, words):
        if name in stations and name in cut:
            m = re.search(pattern, "\n".join(cut[name]))
            if m:
                stations[name]["says"] = words.format(*m.groups())
    for row in READS["says"]:
        say(row["station"], row["pattern"], row["words"])
    checks = READS["checks"]
    if checks["station"] in cut:
        held = [l for l in cut[checks["station"]] if re.search(checks["pattern"], l)]
        runs = {l.split()[0] for l in held} - {checks["not_a_run"]}
        if stations[checks["station"]]["verdict"] == "pass" and held:
            stations[checks["station"]]["says"] = checks["words"].format(len(held), len(runs))

    extra = results / FACTS["findings"]
    if extra.exists():
        for new in json.loads(inputs.text(extra))["stations"]:
            name = new["station"]
            station = stations.setdefault(name, {"station": name, "asks": new.get("asks", ""), "verdict": "not run", "says": "", "lines": []})
            worse = {"not run": 0, "pass": 1, "fail": 2}
            if worse.get(new["verdict"], 0) >= worse[station["verdict"]]:
                station["verdict"] = new["verdict"] if new["verdict"] in worse else "not run"
            if new.get("says"):
                station["says"] = new["says"]
            for f in new.get("findings", []):
                found.add(name, f.get("on") or ["device"], f["what"], f["value"], f.get("limit"), f.get("unit", ""), f.get("sense", "at most"),
                          f.get("holds"), f.get("note", ""), f.get("mark", ""), FACTS["findings"])

    rows = sorted(found.rows, key=lambda f: (f["holds"] is not False, -(f["share"] if f["share"] is not None else -1)))
    for station in stations.values():
        mine = [f for f in rows if f["station"] == station["station"]]
        if any(f["holds"] is False for f in mine) and station["verdict"] == "pass":
            station["odd"] = FACTS["odd"]
    return list(stations.values()), rows, notes


# ---- the whole model ----

def asks_of(root, inputs):
    """What each station asks, from the table in twin/README.md, and the stations' order."""
    twin = FACTS["twin"]
    path = root / twin["readme"]
    out = {}
    if path.exists():
        for line in path.read_text(encoding="utf-8").splitlines():
            m = re.match(twin["table"], line)
            if m and m.group(1) not in out:
                out[m.group(1)] = m.group(2).strip()
    if len(out) < twin["least"]:
        out = dict(STATIONS)
    inputs.note(twin["named"], json.dumps(out, ensure_ascii=False))
    return out


def build(device_path, results, sheets, root, inputs):
    device = json.loads(inputs.text(device_path))
    if "rules" not in device:
        # The limits are the specification's, not the design's. Read them as the Bench does, and count the file as an input.
        import sys
        sys.path.insert(0, str(Path(root) / "bench"))
        import spec
        inputs.text(Path(root) / FACTS["limits"])
        device = spec.composed_data(device)
    results = Path(results)
    sources = device.get("sources", {})

    def source(text):
        key = text.split(",")[0].strip()
        rest = text[len(key):].lstrip(", ") if key in sources else ""
        long = sources.get(key, "")
        link = re.search(r"https?://[^\s]+", long)
        url = link.group() if link and not link.group().endswith("...") else ""
        said = long[:link.start()].rstrip(" ,") if link else long
        return {"text": nice(said or text), "more": nice(rest), "url": url}

    def figure(f):
        if isinstance(f, str) and f:
            return {"amount": nice(f), "mark": "", "from": ""}      # a figure that the file gives with no source
        return {"amount": nice(f[0]), "mark": f[1], "from": nice(f[2])} if isinstance(f, list) and len(f) == 3 else None

    nets = []
    for n in device["nets"]:
        word, says = NET_KINDS.get(n["kind"], (n["kind"], ""))
        nets.append({"name": n["name"], "kind": n["kind"], "word": word, "says": says, "amps": nice(n.get("amps", "")), "why": nice(n.get("why", "")),
                     "stands_on": n.get("stands_on", ""), "mains": n["kind"] not in FACTS["insulated"],
                     "levels": [{"min": l["min"], "max": l["max"], "from": l.get("from", ""), "why": nice(l.get("why", ""))}
                                for l in device.get("levels", []) if l["net"] == n["name"]]})
    names = {n["name"] for n in nets}

    parts = []
    for ref, p in device["parts"].items():
        t = device["types"][p["type"]]
        sym, what, does = kind_of(ref, p["type"])
        pins, at = [], {}
        for pin in t["pins"]:
            if pin["name"] in at:
                at[pin["name"]]["numbers"].append(pin["pin"])
                continue
            at[pin["name"]] = {"name": pin["name"], "numbers": [pin["pin"]], "net": p["pins"].get(pin["name"]), "role": pin["role"],
                               "does": ROLES.get(pin["role"], pin["role"]), "min": pin.get("min", ""), "max": pin.get("max", ""), "side": pin.get("side", "")}
            pins.append(at[pin["name"]])
        for name, net in p["pins"].items():          # a pin that the type doesn't list is still shown
            if name not in at:
                pins.append({"name": name, "numbers": [], "net": net, "role": "passive", "does": "", "min": "", "max": "", "side": ""})
        for pin in pins:
            if pin["net"] and pin["net"] not in names:
                names.add(pin["net"])
                nets.append({"name": pin["net"], "kind": "", "word": FACTS["unlisted_net"], "says": "", "amps": "", "why": "", "stands_on": "", "mains": False, "levels": []})
        sides = []
        for side in t.get("sides", []):
            sides.append([side["name"], [q["name"] for q in pins if q["side"] == side["name"]]])
        land = device["lands"].get(t["land"], {})
        box = [mm(v) for v in land.get("body", ["0 mm", "0 mm", "0 mm", "0 mm"])]
        height = mm(land.get("height", "0 mm"))
        heat = t.get("heat", {})
        value = nice(p.get("value", ""))
        parts.append({"ref": ref, "type": p["type"], "sym": sym, "what": what, "does": does, "value": value, "shown": value,
                      "number": t.get("part", ""), "maker": t.get("maker", ""), "source": source(t.get("source", "")), "mark": t.get("mark", "?"), "land": t["land"], "height": height,
                      "tolerance": p.get("tolerance", ""), "shape": shape_of(sym, t["land"], p["type"], height, box), "pins": pins, "sides": sides,
                      "facts": [dict(figure(v), name=k.replace("_", " ")) for k, v in list(t.get("model", {}).items()) if figure(v)],
                      "ceiling": figure(heat.get("ceiling")), "body": box})

    # ---- the board ----
    log = results / FACTS["board_log"]
    drawn = replay([json.loads(l) for l in inputs.text(log).splitlines() if l.strip()]) if log.exists() else None
    if drawn and not drawn["places"]:
        drawn = None
    index = {n["name"]: i for i, n in enumerate(nets)}
    board, off, changed = None, [], []
    if drawn:
        for i, p in enumerate(parts):
            place = drawn["places"].get(p["ref"])
            if not place:
                off.append(p["ref"])
                continue
            x, y, degrees = place
            old = drawn["parts"].get(p["ref"])
            new = device["parts"][p["ref"]]
            if old and (old["type"] != new["type"] or old["value"] != new.get("value", "") or old["pins"] != new["pins"]):
                changed.append(p["ref"])
            (ax, ay), (bx, by) = turn(*p["body"][:2], degrees), turn(*p["body"][2:], degrees)
            p["place"] = {"x": x, "y": y, "turn": degrees,
                          "box": [round(v, 4) for v in (x + min(ax, bx), y + min(ay, by), x + max(ax, bx), y + max(ay, by))]}
            p["pads"] = []
            numbers = {n: k for k, pin in enumerate(p["pins"]) for n in pin["numbers"]}
            for pad in device["lands"][p["land"]]["pads"]:
                dx, dy = turn(mm(pad[1]), mm(pad[2]), degrees)
                w, h = mm(pad[3]), mm(pad[4])
                if degrees % 180:
                    w, h = h, w
                hole = mm(pad[5]) if len(pad) > 5 else 0
                p["pads"].append([numbers.get(pad[0], -1), round(x + dx, 4), round(y + dy, 4), w, h, hole, 1 if hole and pad[3] == pad[4] else 0, pad[0]])
        board = {"w": drawn["w"], "h": drawn["h"], "thick": mm(device["box"]["board"][0]) if "board" in device.get("box", {}) else FACTS["board_thickness"],
                 "plates": [], "tracks": [], "vias": []}
        for what, _, a in drawn["copper"]:
            net, back = index.get(a["net"], -1), 1 if a.get("side") == "back" else 0
            if what == "plate":
                board["plates"].append([net, back, a["x0"], a["y0"], a["x1"], a["y1"]])
            elif what == "track":
                board["tracks"].append([net, back, a["x0"], a["y0"], a["x1"], a["y1"], a["width"]])
            else:
                board["vias"].append([net, a["x"], a["y"], a["size"], a["drill"]])
    else:
        off = [p["ref"] for p in parts]
    gone = sorted(set(drawn["places"]) - set(device["parts"])) if drawn else []

    stations, findings, widths = read_stations(device, results, parts, nets, asks_of(root, inputs), inputs)
    # Each station's kind, test station or design check, from bench/stations.json: a figure says "Trip station." or
    # "Schematic check.".
    sorted_by = Path(root) / FACTS["sorted"]
    kinds = {s["id"]: s["kind"] for s in json.loads(inputs.text(sorted_by))["stations"]} if sorted_by.exists() else {}
    for n in nets:
        if n["name"] in widths:
            n["width"] = widths[n["name"]]

    # ---- the schematic ----
    path = sheets / (Path(device_path).stem + ".json")
    hints = json.loads(inputs.text(path)) if path.exists() else {}

    def fill(text):
        """Puts the device file's own figures where the hints say {stage.switching} or {U7.value}."""
        def one(m):
            at = device
            steps = m.group(1).split(".")
            if steps[0] in device["parts"]:
                at = device["parts"]
            for step in steps:
                at = at.get(step) if isinstance(at, dict) else None
            at = at[0] if isinstance(at, list) else at
            return nice(at) if isinstance(at, str) else "?"
        return re.sub(r"\{([\w.]+)\}", one, text)

    refs = {p["ref"] for p in parts}

    def sound(text):
        """Leaves out each sentence that names a part which is gone, or a figure which is gone."""
        out = []
        for one in re.split(r"(?<=\.) ", text):
            said = fill(one)
            if "?" not in said and all(r in refs for r in re.findall(r"\b[A-Z]{1,2}\d+\b", one) if letters(r) in KINDS):
                out.append(said)
        return " ".join(out)

    for said, text in hints.get("says", {}).items():
        for p in parts:
            if p["ref"] in said.split():
                p["says"] = sound(text)
    blocks = sheet.lay_out(parts, nets, hints, sound)
    placed = {b["id"] for b in blocks}
    wide_rows = [[[b for b in column if b in placed] for column in row] for row in hints.get("wide", [])]
    wide_rows = [[c for c in row if c] for row in wide_rows]
    told = {b for row in wide_rows for c in row for b in c}
    rest = [b["id"] for b in blocks if b["id"] not in told]
    per = FACTS["sheet"]["per_row"]
    wide_rows += [[[b] for b in rest[i:i + per]] for i in range(0, len(rest), per)]

    def beside(name):
        """What another program left beside the results. The page shows it as it is, without the rows that only a program wants."""
        path = results / name
        if not path.exists():
            return None
        return {k: v for k, v in json.loads(inputs.text(path)).items() if k != "rows"}

    def papers():
        """The box and the label that papers/build.py drew, as they are."""
        names = FACTS["papers"]
        folder = results / names["folder"]
        if not (folder / names["box"]).exists():
            return None
        return {"box": json.loads(inputs.text(folder / names["box"])), "drawing": inputs.text(folder / names["drawing"]), "label": inputs.text(folder / names["label"])}

    for p in parts:
        p.pop("shown")
        p.pop("sides")
        p.pop("body")
    name = device["name"]
    rating = " ".join(nice(v[0]) for v in device.get("rating", {}).values())
    for plain, joined in FACTS["rating_joins"]:
        rating = rating.replace(plain, joined)
    return {
        "name": name, "title": re.sub(r"-(?=\d)", " ", name).capitalize(), "about": nice(device.get("about", "")),
        "rating": rating,
        "parts": parts, "nets": nets, "board": board, "off": off, "changed": changed, "gone": gone,
        "stations": stations, "kinds": kinds, "findings": findings, "marks": MARKS, "scores": beside(FACTS["beside"]["scores"]), "materials": beside(FACTS["beside"]["materials"]), "papers": papers(),
        "sheet": {"blocks": blocks, "wide": wide_rows, "flow": [b for b in hints.get("flow", []) if b in placed]},
    }
