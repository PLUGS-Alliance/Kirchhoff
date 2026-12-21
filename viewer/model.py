"""Reads the device file and what the stations gave for it, and works the page's model out of them.

Nothing here knows a part of the device by its name. Every figure is copied from a file, never worked out again, apart from
the share of a limit that is used and the sums that are named so.
"""

import json
import re
from pathlib import Path

import sheet

# What a part is, by the letters of its reference, and what such a part does.
KINDS = {
    "R": ("resistor", "Resistor", "Lets a current through in proportion to the voltage across it."),
    "C": ("capacitor", "Capacitor", "Holds charge, and keeps a voltage steady for a moment."),
    "L": ("coil", "Coil", "Holds energy in a magnetic field, and keeps a current steady for a moment."),
    "D": ("diode", "Diode", "Lets current through one way only."),
    "Q": ("transistor", "Transistor, used as a switch", "Opens and closes a path when its gate is told to."),
    "T": ("transformer", "Transformer", "Passes energy between windings that don't touch."),
    "U": ("chip", "Chip", "Many small circuits in one case."),
    "F": ("fuse", "Fuse", "Opens for good when too much current flows."),
    "RV": ("varistor", "Varistor", "Stays out of the way until the voltage is too high, then takes the surge."),
    "RT": ("thermistor", "Thermistor", "A resistor that changes with its temperature."),
    "J": ("connector", "Connector", "Where wires join the board."),
    "Y": ("crystal", "Crystal", "Swings at one exact frequency, and so keeps time."),
    "K": ("relay", "Relay", "A switch with real contacts, moved by a coil."),
    "CY": ("capacitor", "Capacitor", "Holds charge, and passes fast noise."),
    "CX": ("capacitor", "Capacitor", "Holds charge, and passes fast noise."),
    "FB": ("coil", "Ferrite bead", "Turns fast noise into a little heat."),
    "SW": ("plain", "Switch", "Opens and closes a path by hand."),
}

NET_KINDS = {
    "live": ("Live", "Joined to the mains' live wire, before or after a fuse or a switch."),
    "rectified": ("Rectified", "At mains potential, after a rectifier or a bridge."),
    "divided": ("Divided", "Part-way down a chain of resistors from the mains."),
    "neutral": ("Neutral", "Joined to the mains' neutral wire."),
    "hot": ("Hot ground", "Low voltage that isn't insulated from the mains."),
    "earth": ("Earth", "Joined to the protective earth."),
    "low": ("Low voltage", "Low voltage, insulated from the mains."),
    "contact": ("Open contact", "A switch's unused contact."),
    "riding": ("Standing low voltage", "Low voltage that stands on a net at mains potential. Don't touch it."),
    "swing": ("Insulated, over 60 V", "Insulated from the mains, and above 60 V."),
}

ROLES = {
    "input": "input", "pulled_input": "input with its own pull", "asked": "input that asks for a level", "output": "output",
    "both": "input and output", "tri_state": "output that can let go", "pulls": "pulls down, or lets go",
    "power_in": "takes power", "power_out": "gives power", "power_return": "power's return", "passive": "", "unused": "not used",
}

MARKS = {"K": "Known", "E": "Estimated", "?": "A guess"}

STATIONS = {     # used where twin/README.md can't be read
    "schematic": "Is everything wired, insulated, and inside its voltage limits?",
    "firmware": "Does the real program start, wait its five minutes, keep its time and fail safe?",
    "trip": "Does the inverter let go in time in every island that we can find, and hold on when the mains are healthy?",
    "circuit": "Do the real part values do what the other stations took as given?",
    "board": "Can it be placed and routed with every distance, width and joint?",
    "factory": "Do the Gerber, drill, parts and placement files say the same board?",
    "heat": "Is each part below its ceiling, in still air?",
}

LENGTHS = {"nm": 1e-6, "um": 1e-3, "mm": 1.0, "cm": 10.0, "m": 1000.0}


def mm(text):
    amount, unit = text.split()
    return round(float(amount) * LENGTHS[unit], 6)


def nice(text):
    """A text of the device file with the usual signs for its units."""
    for ugly, sign in (("degC", "°C"), ("Mohm", "MΩ"), ("kohm", "kΩ"), ("mohm", "mΩ"), ("uohm", "μΩ"), ("ohm", "Ω"), ("A2s", "A²s"), ("mm2", "mm²")):
        text = re.sub(rf"(?<![A-Za-z]){ugly}\b", sign, text)
    return re.sub(r"(?<=\d )u(?=(F|H|A|V|W|s|m|J)\b)", "μ", text)


def number(text):
    value = float(text)
    return int(value) if value == int(value) else value


def letters(ref):
    return re.match(r"[A-Za-z]*", ref).group().upper()


def kind_of(ref, name):
    word = letters(ref)
    while word and word not in KINDS:
        word = word[:-1]
    sym, says, does = KINDS.get(word, ("plain", "Part", ""))
    low = name.lower()
    if sym == "diode" and "led" in re.split(r"[^a-z]", low):
        return "led", "Light", "Glows when a current passes."
    if sym == "coil" and "choke" in low:
        return "choke", "Choke", "Two coils on one core. They let the mains' current through and hold back noise that both wires carry."
    if word == "J" and "header" in low:
        return sym, "Pin header", does
    if sym == "chip":
        for key, words, does in (("driver", "Gate driver", "Turns a weak order into a strong push for a switch's gate."),
                                 ("ldo", "Voltage regulator", "Holds a steady voltage below the one it is fed."),
                                 ("module", "Supply module", "Makes one voltage out of another."),
                                 ("controller", "Microcontroller", "A small computer. It runs the inverter's program.")):
            if key in low:
                return sym, words, does
    return sym, says, does


def shape_of(sym, land, name, height, box):
    """The simple solid that stands for a part in the 3D view."""
    land, name = land.lower(), name.lower()
    w, d = box[2] - box[0], box[3] - box[1]
    if sym == "capacitor" and ("radial" in land or "bulk" in name) and abs(w - d) < .5:
        return "can"
    if "axial" in land or sym == "fuse" and height > 3:
        return "rod-glass" if sym == "fuse" else "rod"
    if sym == "varistor" or land.startswith("disc"):
        return "disc"
    if sym == "choke":
        return "ring"
    if sym == "transformer":
        return "core"
    if sym == "coil":
        return "drum" if height > 2 else "chip2"
    if sym == "connector":
        return "pins" if "header" in land or "header" in name else "terminal"
    if sym == "crystal":
        return "metal"
    if sym == "relay":
        return "box"
    if sym in ("transistor", "chip", "diode") and height <= 6:
        return "case"
    if sym == "chip":
        return "module"
    if sym == "capacitor" and height > 4:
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


BY_UNIT = {"mT": "Magnetic flux in the core", "V": "Voltage", "A": "Current", "W": "Heat", "degC": "Temperature"}


def sections(text):
    """verdicts.txt, cut at its headings. What stands after the last station is the carry's own summary."""
    out, name = {}, None
    for line in text.splitlines():
        if line.startswith("== "):
            name = line[3:].strip()
            out[name] = []
        elif name and re.match(r"\d+(\.\d+)? s [a-z-]+: (PASS|FAIL)", line):
            name = None
        elif name is not None:
            out[name].append(line.rstrip())
    return {k: [l for l in v if l.strip()] for k, v in out.items()}


def verdict_of(lines):
    words = [m.group() for l in lines for m in [re.search(r"\b(PASS|FAIL)\b", l)] if m and not l.startswith("  ")]
    return "fail" if "FAIL" in words else "pass" if words else "not run"


def line_after(lines, word="PASS"):
    for l in lines:
        m = re.match(rf"(?:[a-z-]+: )?(PASS|FAIL)[.:]?\s*(.*)", l)
        if m and m.group(2):
            said = m.group(2).rstrip(".")
            return said[0].upper() + said[1:] + "."
    return ""


def read_stations(device, results, parts, nets, asks, inputs):
    found = Findings([p["ref"] for p in parts], [n["name"] for n in nets])
    path = results / "verdicts.txt"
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
    brains = [p["ref"] for p in parts if p["what"] == "Microcontroller"]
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
        where, src = station["station"], "verdicts.txt"
        text = "\n".join(lines)

        # "<what> is 6.075 mm, and has to be 6.000"
        for m in re.finditer(r"^\s*(?:the )?(.+?) is ([\d.]+) (\S+), and has to be ([\d.]+)$", text, re.M):
            what = m.group(1)[0].upper() + m.group(1)[1:]
            found.add(where, ["device"], what, m.group(2), m.group(4), m.group(3), "at least", src=src)

        if where == "heat" and name == "heat":
            rows, case = {}, ""
            for l in lines:
                m = re.match(r"\s*with (.+):$", l)
                if m:
                    case = m.group(1)
                m = re.match(r"\s*(\S+)\s+([\d.]+) W\s+(-?[\d.]+) degC inside, and ([\d.]+) at most", l)
                if m:
                    rows.setdefault(m.group(1), []).append((float(m.group(3)), m.group(3), m.group(4), m.group(2), case))
                m = re.search(r"the board at ([\d.]+) at most", l)
                if m:
                    rows.setdefault(" board", []).append((float(m.group(1)), m.group(1), None, "", case))
            for ref, cases in rows.items():
                cases.sort(key=lambda c: -c[0])
                worst, rest = cases[0], cases[1:]
                note = f"{worst[3]} W of heat goes in. " if worst[3] else ""
                if worst[4]:
                    note += f"This is with {worst[4]}."
                for other in rest:
                    note += f" With {other[4]} it is {other[1]} °C."
                if ref == " board":
                    most = limit("box.board_most")
                    found.add(where, ["device"], "The hottest place in the board", worst[1], most and most[0], "degC", note=note.strip(), src=src)
                elif ref in found.parts:
                    found.add(where, [f"part:{ref}"], "Temperature inside", worst[1], worst[2], "degC", note=note.strip(), src=src)

        for m in re.finditer(r"^\s*(\S+)\s+holds what the parts stand: (\d+) limits hold, the nearest is (\S+) at ([\d.]+) of ([\d.]+) (\S+)$", text, re.M):
            run, many, ref, value, most, unit = m.groups()
            found.add(where, found.known(ref), BY_UNIT.get(unit, "Nearest of its limits"), value, most, unit,
                      note=f"The nearest of {many} limits in the run “{run}”.", src=src)
        for pattern, what, key in (
            (r"holds each part's own law: \d+ branches keep theirs within ([\d.]+) %, worst (\S+) ", "How far the simulation strays from a part's own law", "circuit.law"),
            (r"holds Kirchhoff's current law: the currents at \d+ nodes close within ([\d.]+) %", "How far the currents into a joint are from adding up to nothing", "circuit.agree"),
        ):
            hits = [(float(m.group(1)), m) for m in re.finditer(pattern, text)]
            if hits and limit(key):
                m = max(hits, key=lambda h: h[0])[1]
                ref = m.group(2) if m.re.groups > 1 else None
                found.add(where, found.known(ref) if ref else ["device"], what, m.group(1), limit(key)[0], "%",
                          note="The worst of the runs. This judges the simulation, not the part.", src=src)
        m = re.search(r"holds the current's distortion: ([\d.]+) % by ngspice over one cycle, and the rule allows ([\d.]+) %", text)
        if m:
            found.add(where, at_mains, "Distortion of the current into the mains", m.group(1), m.group(2), "%", note="By ngspice.", src=src)
        m = re.search(r"power goes out for ([\d.]+) ms after the switch opens, and the rule allows ([\d.]+) ms", text)
        if m:
            found.add(where, at_mains, "How long power still goes out after the mains are gone", m.group(1), m.group(2), "ms",
                      note="The island that lived longest, solved again by ngspice.", src=src)
        m = re.search(r"holds the power sent: ([\d.]+) W into the mains at ([\d.]+) W rated, and ([\d.]+) W lost", text)
        if m:
            found.add(where, at_mains, "Power into the mains", m.group(1), None, "W",
                      note=f"Rated {m.group(2)} W. {m.group(3)} W is lost in the parts.", src=src)

        if where == "trip" and name == "trip":
            m = re.search(r"the longest of (\d+) islands lived ([\d.]+) ms, and the rule allows ([\d.]+) ms", text)
            if m:
                found.add(where, at_mains, "How long power still goes out after the mains are gone", m.group(2), m.group(3), "ms",
                          note=f"The longest of {m.group(1)} islands.", src=src)
            m = re.search(r"distortion ([\d.]+) %", text)
            if m and limit("rules.distortion"):
                found.add(where, at_mains, "Distortion of the current into the mains", m.group(1), limit("rules.distortion")[0], "%", src=src)
            for group, key, scale in (("voltage far out", "rules.far_time", 1), ("frequency far out", "rules.far_time", 1), ("voltage near out", "rules.near_time", 1000)):
                m = re.search(rf"{group}\s+(\d+) runs,.*?longest ([\d.]+)\s+ms", text)
                most = limit(key)
                if m and most:
                    most_ms = float(most[0]) * (1000 if most[1] == "s" else 1)
                    found.add(where, at_mains, f"Time to let go, {group}", m.group(2), most_ms, "ms", note=f"The longest of {m.group(1)} runs.", src=src)
            m = re.search(r"the longest ([\d.]+) us", text)
            if m and limit("chip.busy") and limit("control.tick"):
                most = float(limit("control.tick")[0]) * float(limit("chip.busy")[0]) / 100
                found.add(where, found.known(*brains), "The longest tick of the program", m.group(1), most, "us", src=src)

        if where == "firmware" and name == "firmware":
            m = re.search(r"its longest tick takes ([\d.]+) of ([\d.]+) us", text)
            if m:
                found.add(where, found.known(*brains), "The longest tick of the program", m.group(1), m.group(2), "us", src=src)
            m = re.search(r"waits ([\d.]+) s before it feeds", text)
            if m and limit("rules.wait"):
                found.add(where, found.known(*brains), "Wait before it feeds the wires", m.group(1), limit("rules.wait")[0], "s", "at least", src=src)
            hits = [(float(m.group(2)), m) for m in re.finditer(r"^\s*(.+?): drivers off within [\d.]+ ms, a switch on for ([\d.]+) us of the ([\d.]+) us", text, re.M)]
            if hits:
                m = max(hits, key=lambda h: h[0])[1]
                found.add(where, found.known(*cores), "How long a fault can leave the switch on", m.group(2), m.group(3), "us",
                          note=f"The worst of {len(hits)} faults: {m.group(1).strip()}.", src=src)
            hits = [(int(m.group(2)) / int(m.group(3)), m) for m in re.finditer(r"stack of (.+?): (\d+) of (\d+) bytes", text)]
            if hits:
                m = max(hits, key=lambda h: h[0])[1]
                found.add(where, found.known(*brains), f"Memory for the stack of {m.group(1)}", m.group(2), m.group(3), "bytes", note="The fullest of its stacks.", src=src)

    notes = {}
    board_lines = cut.get("board", [])
    for l in board_lines:
        m = re.match(r"nets whose current sets their width, in mm: (.+)", l)
        if m:
            words = m.group(1).split()
            notes = {n: number(w) for n, w in zip(words[::2], words[1::2]) if n in found.nets}

    # A sentence of our own where the verdict's line says little.
    def say(name, pattern, words):
        if name in stations and name in cut:
            m = re.search(pattern, "\n".join(cut[name]))
            if m:
                stations[name]["says"] = words.format(*m.groups())
    say("factory", r"(\d+) pieces read back from (\d+) files, and each is on the board", "{0} pieces read back from {1} files, and each is on the board.")
    if "circuit" in cut:
        held = [l for l in cut["circuit"] if re.search(r"\bholds\b", l)]
        runs = {l.split()[0] for l in held} - {"parts"}
        if stations["circuit"]["verdict"] == "pass" and held:
            stations["circuit"]["says"] = f"All {len(held)} checks hold, over {len(runs)} runs of ngspice."

    extra = results / "findings.json"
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
                          f.get("holds"), f.get("note", ""), f.get("mark", ""), "findings.json")

    rows = sorted(found.rows, key=lambda f: (f["holds"] is not False, -(f["share"] if f["share"] is not None else -1)))
    for station in stations.values():
        mine = [f for f in rows if f["station"] == station["station"]]
        if any(f["holds"] is False for f in mine) and station["verdict"] == "pass":
            station["odd"] = "A figure of this station is past its limit, but the station says pass."
    return list(stations.values()), rows, notes


# ---- the whole model ----

def asks_of(root, inputs):
    """What each station asks, from the table in twin/README.md, and the stations' order."""
    path = root / "twin" / "README.md"
    out = {}
    if path.exists():
        for line in path.read_text(encoding="utf-8").splitlines():
            m = re.match(r"\| `([a-z-]+)` \| (.+?\?) \|", line)
            if m and m.group(1) not in out:
                out[m.group(1)] = m.group(2).strip()
    if len(out) < 3:
        out = dict(STATIONS)
    inputs.note("twin/README.md (its table of stations)", json.dumps(out, ensure_ascii=False))
    return out


def build(device_path, results, sheets, root, inputs):
    device = json.loads(inputs.text(device_path))
    if "rules" not in device:
        # The limits are the specification's, not the design's. Read them as the Bench does, and count the file as an input.
        import sys
        sys.path.insert(0, str(Path(root) / "bench"))
        import spec
        inputs.text(Path(root) / "requirements" / "limits" / "micro-inverter.json")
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
                     "stands_on": n.get("stands_on", ""), "mains": n["kind"] not in ("low", "swing"),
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
                nets.append({"name": pin["net"], "kind": "", "word": "Not in the device's list of nets", "says": "", "amps": "", "why": "", "stands_on": "", "mains": False, "levels": []})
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
    log = results / "board.jsonl"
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
        board = {"w": drawn["w"], "h": drawn["h"], "thick": mm(device["box"]["board"][0]) if "board" in device.get("box", {}) else 1.6,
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
    sorted_by = Path(root) / "bench" / "stations.json"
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
    per = 4
    wide_rows += [[[b] for b in rest[i:i + per]] for i in range(0, len(rest), per)]

    def beside(name):
        """What another program left beside the results. The page shows it as it is, without the rows that only a program wants."""
        path = results / name
        if not path.exists():
            return None
        return {k: v for k, v in json.loads(inputs.text(path)).items() if k != "rows"}

    def papers():
        """The box and the label that papers/build.py drew, as they are."""
        folder = results / "papers"
        if not (folder / "box.json").exists():
            return None
        return {"box": json.loads(inputs.text(folder / "box.json")), "drawing": inputs.text(folder / "box.svg"), "label": inputs.text(folder / "label.svg")}

    for p in parts:
        p.pop("shown")
        p.pop("sides")
        p.pop("body")
    name = device["name"]
    return {
        "name": name, "title": re.sub(r"-(?=\d)", " ", name).capitalize(), "about": nice(device.get("about", "")),
        "rating": " ".join(nice(v[0]) for v in device.get("rating", {}).values()).replace(" V ", " V, ").replace(" W ", " W, "),
        "parts": parts, "nets": nets, "board": board, "off": off, "changed": changed, "gone": gone,
        "stations": stations, "kinds": kinds, "findings": findings, "marks": MARKS, "scores": beside("scorecard.json"), "materials": beside("materials.json"), "papers": papers(),
        "sheet": {"blocks": blocks, "wide": wide_rows, "flow": [b for b in hints.get("flow", []) if b in placed]},
    }
