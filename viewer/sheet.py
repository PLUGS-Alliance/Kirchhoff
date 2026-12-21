"""Works out the schematic: which block a part is in, where its symbol stands, and the way of every wire.

`sheets/<device>.json` may say where the parts of a block stand. Nothing depends on it: a part that it doesn't know gets a
place near what it joins, and a device with no such file gets blocks of its own. The wires always come from the device
file, never from the hints. A wire that finds no way becomes two labels, so a net is never lost.
"""

import heapq
import re

import symbols
from symbols import FACTS, REF, TAG, text_box, wide

SHEET = FACTS["sheet"]
WIDTH = SHEET["width"]      # a block is this wide at most, so that it can be read on a phone held upright
HEAD = SHEET["head"]        # the size of a block's name
SAYS = SHEET["says"]        # the size of the sentence under it
WAYS = ((1, 0), (0, 1), (-1, 0), (0, -1))


def meet(a, b, gap=0.0):
    return a[0] < b[2] + gap and b[0] < a[2] + gap and a[1] < b[3] + gap and b[1] < a[3] + gap


def is_ground(net):
    return SHEET["ground_has"] in net.upper() or net.upper() in SHEET["grounds"]


def make(part, where=None):
    """The symbol of a part. A part whose pins don't suit its symbol is a box with the pins' names."""
    ref, sym, names = part["ref"], part["sym"], [p["name"] for p in part["pins"]]
    where = where or {}
    sides = part["sides"]
    two = {"resistor": symbols.resistor, "capacitor": symbols.capacitor, "coil": symbols.coil, "fuse": symbols.fuse,
           "varistor": symbols.varistor, "thermistor": symbols.thermistor, "crystal": symbols.crystal}
    if len(names) == 2 and "left" not in where:
        if sym in two:
            return two[sym](ref, names)
        if sym in ("diode", "led"):
            order = names if names[0].upper().startswith("K") or names[1].upper().startswith("A") else names[::-1]
            return symbols.diode(ref, order, sym == "led")
        if sym not in ("connector", "chip"):
            return symbols.plain_two(ref, names)
    if sym == "transistor" and len(names) == 3:
        upper = {n.upper(): n for n in names}
        for g, d, s in (("G", "D", "S"), ("B", "C", "E")):
            if set(upper) == {g, d, s}:
                return symbols.transistor(ref, upper[g], upper[d], upper[s])
    pairs = [s for s in sides if len(s[1]) == 2]
    if sym == "transformer" and len(sides) >= 2 and len(pairs) == len(sides):
        return symbols.transformer(ref, [s[1] for s in sides])
    if sym in ("choke", "coil") and len(sides) == 2 and len(pairs) == 2:
        return symbols.choke(ref, [s[1] for s in sides])
    if sym == "relay":
        coils = [s[1] for s in sides if "coil" in s[0].lower() and len(s[1]) == 2]
        rest = [s[1] for s in sides if "coil" not in s[0].lower() and len(s[1]) in (2, 3)]
        if not sides:
            coil = [n for n in names if re.fullmatch(r"A[12]", n.upper())] or [n for n in names if re.fullmatch(r"COIL.*", n.upper())]
            others = [n for n in names if n not in coil]
            if len(coil) == 2 and len(others) in (2, 3):
                coils, rest = [coil], [others]
        if len(coils) == 1 and rest and 2 + sum(map(len, rest)) == len(names):
            return symbols.relay(ref, coils[0], rest)
    left, right = where.get("left"), where.get("right")
    if left is None:
        left, right = [], []
        if sym == "connector":
            right = names
        else:
            for pin in part["pins"]:
                (right if pin["role"] in ("output", "power_out", "pulls", "unused") else left).append(pin["name"])
            while len(left) > len(right) + 1 and len(left) > 4:
                right.append(left.pop())
    else:
        right = right or []
        left, right = [n if n in names else "" for n in left], [n if n in names else "" for n in right]
        for pin in part["pins"]:
            if pin["name"] not in left and pin["name"] not in right:
                (right if pin["net"] is None or len(right) < len(left) else left).append(pin["name"])
    return symbols.chip(ref, left, right, where.get("w"))


class Tag:
    """A net's name at the end of a wire. The way says where the name stands from the wire's end."""

    def __init__(self, net, x, y, way, port=False):
        self.net, self.x, self.y, self.way, self.port = net, x, y, way, port
        w, h = wide(net, TAG) + .8, 1.6
        dx, dy = way
        self.ground = is_ground(net) and dy > 0
        if self.ground:
            self.box = (x - max(w - .6, 1.6) / 2, y + .3, x + max(w - .6, 1.6) / 2, y + 2.9)
        elif dx:
            self.box = (x + .5, y - h / 2, x + .5 + w, y + h / 2) if dx > 0 else (x - .5 - w, y - h / 2, x - .5, y + h / 2)
        else:
            self.box = (x - w / 2, y + .5, x + w / 2, y + .5 + h) if dy > 0 else (x - w / 2, y - .5 - h, x + w / 2, y - .5)


class Block:
    def __init__(self, key, name, says, wires_here):
        self.key, self.name, self.says = key, name, says
        self.wires_here = wires_here      # whether a net is drawn as wires in this block, or as a name at each pin
        self.symbols = []
        self.tags = []
        self.used = {}                    # (x, y) -> {net: set of ways}
        self.via = {}                     # net -> points that its wire has to pass, the first two of them before all else, where the hints ask for it
        self.bounds = [0, 0, WIDTH, 10]

    # ---- what is in the way ----

    def solid(self):
        boxes = [(s.box[0] - .1, s.box[1] - .1, s.box[2] + .1, s.box[3] + .1) for s in self.symbols] + [t.box for t in self.tags]
        for s in self.symbols:
            boxes += [text_box(t) for t in s.texts if t[5] != "pin"]
        return boxes

    def pins(self):
        out = []
        for s in self.symbols:
            for name, (x, y, dx, dy) in s.pins.items():
                out.append((s, name, s.nets.get(name), round(x), round(y), dx, dy))
        return out

    def ready(self):
        """Marks the grid's points and steps that something stands on. A point is a whole number: its row times the
        width of the grid, and its column."""
        x0, y0, x1, y1 = self.bounds
        self.across = across = x1 - x0 + 1
        size = across * (y1 - y0 + 1)
        self.at = lambda x, y: (y - y0) * across + x - x0
        self.point = lambda i: (i % across + x0, i // across + y0)
        shut = [False] * size
        free = [[True] * size for _ in WAYS]
        for x in range(x0, x1 + 1):
            free[1][self.at(x, y1)] = free[3][self.at(x, y0)] = False
        for y in range(y0, y1 + 1):
            free[0][self.at(x1, y)] = free[2][self.at(x0, y)] = False
        for bx0, by0, bx1, by1 in self.solid():
            for x in range(max(int(bx0) - 2, x0), min(int(bx1) + 3, x1) + 1):
                for y in range(max(int(by0) - 2, y0), min(int(by1) + 3, y1) + 1):
                    i = self.at(x, y)
                    if bx0 < x < bx1 and by0 < y < by1:
                        shut[i] = True
                    if x < x1 and bx0 < x + 1 and x < bx1 and by0 < y < by1:
                        free[0][i] = free[2][i + 1] = False
                    if y < y1 and by0 < y + 1 and y < by1 and bx0 < x < bx1:
                        free[1][i] = free[3][i + across] = False
        self.shut, self.free = shut, free
        self.owner = {}
        for _, _, net, x, y, dx, dy in self.pins():
            self.owner[(x, y)] = net or "-"
        for t in self.tags:
            self.owner[(t.x, t.y)] = t.net

    def way_to(self, net, start, goals):
        """The cheapest way from a point to any of the goals. Bends and crossings cost extra."""
        if start in goals:
            return [start]
        across, free, shut = self.across, self.free, self.shut
        moves = (1, across, -1, -across)
        gx0, gx1 = min(g[0] for g in goals), max(g[0] for g in goals)
        gy0, gy1 = min(g[1] for g in goals), max(g[1] for g in goals)
        aim = {self.at(*g) for g in goals}
        wall, crowd = set(), {}              # other nets' pins, and the points beside them
        x0, y0, x1, y1 = self.bounds
        for (x, y), owner in self.owner.items():
            if owner != net and x0 <= x <= x1 and y0 <= y <= y1:
                i = self.at(x, y)
                wall.add(i)
                for step in moves:
                    crowd[i + step] = crowd.get(i + step, 0) + .6
        block, cross = set(), {}             # other nets' bends and ends, and the way that their straight wires run
        for (x, y), nets in self.used.items():
            for other, ways in nets.items():
                if other != net:
                    i = self.at(x, y)
                    if ways == {0, 2} and i not in cross:
                        cross[i] = 0
                    elif ways == {1, 3} and i not in cross:
                        cross[i] = 1
                    else:
                        block.add(i)
        block |= wall
        rests = {}

        def rest(i):
            if i not in rests:
                x, y = self.point(i)
                rests[i] = max(gx0 - x, 0, x - gx1) + max(gy0 - y, 0, y - gy1)
            return rests[i]

        first = self.at(*start)
        best, back, heap, n = {}, {}, [(rest(first), 0, 0, first, -1)], 0
        push, pop = heapq.heappush, heapq.heappop
        while heap:
            _, _, cost, i, d = pop(heap)
            if i in aim:
                out, at = [], (i, d)
                while at:
                    out.append(self.point(at[0]))
                    at = back.get(at)
                return out[::-1]
            if cost > best.get((i, d), cost):
                continue
            straight = i in cross
            for e in (0, 1, 2, 3):
                if d >= 0 and ((e + 2) % 4 == d or straight and e != d) or not free[e][i]:
                    continue
                j = i + moves[e]
                if j in block or shut[j] and j not in aim:
                    continue
                new = cost + 1 + crowd.get(j, 0)
                if j in cross:
                    if cross[j] == e % 2 or j in aim:
                        continue                  # crossing is only fair where the other wire runs straight across
                    new += 5
                if d >= 0 and e != d:
                    new += 2.2
                if new < best.get((j, e), 1e9) - 1e-9:
                    best[(j, e)] = new
                    back[(j, e)] = (i, d)
                    n += 1
                    push(heap, (new + rest(j), n, new, j, e))
        return None

    def lay(self, net, way):
        for (ax, ay), (bx, by) in zip(way, way[1:]):
            d = WAYS.index((bx - ax, by - ay))
            self.used.setdefault((ax, ay), {}).setdefault(net, set()).add(d)
            self.used.setdefault((bx, by), {}).setdefault(net, set()).add((d + 2) % 4)

    def cost_of(self, way):
        bends = sum(1 for a, b, c in zip(way, way[1:], way[2:]) if (b[0] - a[0], b[1] - a[1]) != (c[0] - b[0], c[1] - b[1]))
        return len(way) + 2.2 * bends

    def route(self, nets):
        """Joins each net's ends. Gives what it cost, and the ends that stayed alone."""
        self.used, total, alone = {}, 0, []
        for net, ends in nets:
            points = sorted(set(ends))
            if len(points) < 2:
                continue
            # The two ends that are nearest to each other begin the net, and the nearest of the rest joins in turn.
            first = min(points, key=lambda p: (sorted(abs(p[0] - q[0]) + abs(p[1] - q[1]) for q in points)[1], p))
            # Where the hints give a way, it comes before all else.
            via = self.via.get(net, [])
            if via:
                first = via[0]
            tree, left = {first}, [p for p in points if p != first]
            while left:
                if len(tree) == 1 and len(via) > 1:
                    left.sort(key=lambda p: (p != via[1], p))
                else:
                    left.sort(key=lambda p: (min(abs(p[0] - t[0]) + abs(p[1] - t[1]) for t in tree), p))
                point = left.pop(0)
                way = self.way_to(net, point, tree)
                if way is None:
                    alone.append((net, point))
                    total += 400
                    continue
                self.lay(net, way)
                total += self.cost_of(way)
                tree.update(way)
        return total, alone

    def ends(self):
        """The points that each wired net has to join."""
        nets = {}
        for s, name, net, x, y, dx, dy in self.pins():
            if net and self.wires_here(net):
                nets.setdefault(net, []).append((x, y))
        for t in self.tags:
            if t.port:
                nets.setdefault(t.net, []).append((t.x, t.y))
        for net, points in self.via.items():
            if net in nets:
                nets[net] += points
        return nets

    def best_route(self, tries=6):
        self.ready()
        nets = self.ends()

        def reach(item):
            xs, ys = [p[0] for p in item[1]], [p[1] for p in item[1]]
            return (max(xs) - min(xs) + max(ys) - min(ys), item[0])

        order = sorted(nets.items(), key=reach)
        best = None
        for attempt in range(tries):
            total, alone = self.route(order)
            if best is None or total < best[0] - 1e-9:
                best = (total, alone, self.used, list(order))
            if alone:
                first = {net for net, _ in alone}
                order = [i for i in order if i[0] in first] + [i for i in order if i[0] not in first]
            else:
                k = (attempt * 5 + 1) % max(len(order), 1)      # a few other orders, the same ones on every run
                order = order[k:] + order[:k] if attempt % 2 else order[::-1]
        self.total, self.alone, self.used = best[0], best[1], best[2]
        return self.total

    # ---- placing ----

    def add(self, symbol, nets, value, side):
        symbol.nets = nets
        if side:
            symbol.name(value, side)
        self.symbols.append(symbol)

    def stands(self, space_for_names=False):
        """All that takes space: symbols, words, names, pins and wires. With `space_for_names`, also the place beside each
        pin where its net's name would stand, should no wire find a way to it."""
        out = self.solid() + [(x, y, x, y) for _, _, _, x, y, _, _ in self.pins()]
        for (x, y), nets in self.used.items():
            for ways in nets.values():
                for d in ways:
                    dx, dy = WAYS[d]
                    out.append((min(x, x + dx / 2), min(y, y + dy / 2), max(x, x + dx / 2), max(y, y + dy / 2)))
        if space_for_names:
            named = {(t.x, t.y) for t in self.tags}
            out += [Tag(net, x, y, (dx, dy)).box for _, _, net, x, y, dx, dy in self.pins() if net and (x, y) not in named]
        return out

    def clear(self, box, gap=.15, among=None):
        x0, y0, x1, y1 = box[0] - gap, box[1] - gap, box[2] + gap, box[3] + gap
        for b in self.stands() if among is None else among:
            if x0 < b[2] and b[0] < x1 and y0 < b[3] and b[1] < y1:
                return False
        return True

    def tag_pin(self, net, x, y, way, port=False):
        """Puts a net's name at a pin, on the pin's own side if there is station."""
        among = self.stands()
        for d in [way] + [w for w in WAYS if w != way]:
            tag = Tag(net, x, y, d, port)
            if self.clear(tag.box, .05, among):
                self.tags.append(tag)
                return tag
        tag = Tag(net, x, y, way, port)
        self.tags.append(tag)
        return tag

    def find_spot(self, net):
        """A free place for a net's name, near one of its pins or its wires."""
        points = [(x, y) for (x, y), nets in self.used.items() if net in nets]
        points += [(x, y) for _, _, n, x, y, _, _ in self.pins() if n == net]
        best, among = None, self.stands()
        for px, py in sorted(set(points)):
            for r in range(0, 9):
                for dx in range(-r, r + 1):
                    for dy in {r - abs(dx), abs(dx) - r}:
                        x, y = px + dx, py + dy
                        if best and r >= best[0]:
                            continue
                        if self.used.get((x, y)) and net not in self.used[(x, y)] or self.owner.get((x, y), net) != net:
                            continue
                        if not (self.bounds[0] <= x <= self.bounds[2] and self.bounds[1] <= y <= self.bounds[3]) or self.shut[self.at(x, y)]:
                            continue
                        for way in ((1, 0), (-1, 0), (0, -1), (0, 1)):
                            tag = Tag(net, x, y, way, True)
                            b = tag.box
                            if b[0] < .4 or b[2] > WIDTH - .4 or b[1] < .4 or not self.clear(b, .2, among):
                                continue
                            best = (r, x, y, way)
                            break
        return best


def wrap(text, size, width):
    lines, line = [], ""
    for word in text.split():
        if line and wide(line + " " + word, size) > width:
            lines.append(line)
            line = ""
        line = (line + " " + word).strip()
    return lines + [line] if line else lines


def place_auto(block, part, hints):
    """A place for a part that the hints don't know: near what it joins, where nothing stands yet."""
    nets = {p["name"]: p["net"] for p in part["pins"]}
    near = {}
    for _, _, net, x, y, _, _ in block.pins():
        if net and net in nets.values() and block.wires_here(net):
            near.setdefault(net, []).append((x, y))
    for (x, y), here in block.used.items():
        for net in here:
            if net in nets.values():
                near.setdefault(net, []).append((x, y))
    low = max([b[3] for b in block.solid()] + [y for _, y in block.used] + [0])
    best = None
    turns = (0, 90, 180, 270) if len(nets) == 2 else (0,)
    among = block.stands(space_for_names=True)
    for rot in turns:
        for mirror in ((False, True) if len(nets) > 2 else (False,)):
            trial = make(part, hints).move(0, 0, rot, mirror)
            trial.nets = nets
            trial.name(part["shown"], "r" if rot % 180 or part["sym"] in ("transistor", "relay") else "s")
            boxes = [trial.box] + [text_box(t) for t in trial.texts if t[5] != "pin"]
            pins = []
            for name, (x, y, dx, dy) in trial.pins.items():
                pins.append((nets[name], round(x), round(y), dx, dy))
                boxes.append(Tag(nets[name] or "x", x, y, (dx, dy)).box)
            whole = (min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes))
            for y in range(1 - int(whole[1]), int(low + 4 - whole[1])):
                for x in range(1 - int(whole[0]), int(WIDTH - 1 - whole[2]) + 1):
                    cost = y * .02
                    for net, px, py, _, _ in pins:
                        if net in near:
                            cost += min(abs(px + x - a) + abs(py + y - b) for a, b in near[net])
                    if best and cost >= best[0]:
                        continue
                    moved = [(b[0] + x, b[1] + y, b[2] + x, b[3] + y) for b in boxes]
                    if all(block.clear(b, .3, among) for b in moved):
                        best = (cost, x, y, rot, mirror)
    if best is None:
        best = (0, WIDTH // 2, int(low) + 6, 0, False)
    _, x, y, rot, mirror = best
    symbol = make(part, hints).move(x, y, rot, mirror)
    block.add(symbol, nets, part["shown"], "r" if rot % 180 or part["sym"] in ("transistor", "relay") else "s")


def lay_out(parts, nets, hints, fill):
    """Gives the blocks of the schematic, each with its symbols, wires and names. `fill` puts the device's figures in."""
    by_ref = {p["ref"]: p for p in parts}
    joins = {}
    for p in parts:
        for pin in p["pins"]:
            if pin["net"]:
                joins.setdefault(pin["net"], set()).add(p["ref"])
    flags = set(hints.get("names_only", []))
    if not hints:
        flags = {n for n, refs in joins.items() if len(refs) >= SHEET["names_only_from"]}
    flags |= {n for n in joins if is_ground(n)}

    specs, home = [], {}
    for spec in hints.get("blocks", []):
        spec = dict(spec, parts={r: w for r, w in spec["parts"].items() if r in by_ref})
        if spec["parts"]:
            specs.append(spec)
            for r in spec["parts"]:
                home[r] = spec["id"]

    # Parts that the hints don't know go to the block that they share the most with. A net that few parts share says more.
    strange = [p["ref"] for p in parts if p["ref"] not in home]
    if not specs:
        anchors = [r for r in strange if len(by_ref[r]["pins"]) > 2] or strange[:1]
        for r in anchors:
            own = SHEET["own_block"]
            specs.append({"id": own["id"] + re.sub(r"[^a-z0-9]+", "-", r.lower()), "name": own["name"].replace("{ref}", r), "does": "", "parts": {}})
            home[r] = specs[-1]["id"]
    waiting, rounds = [r for r in strange if r not in home], 0
    while waiting and rounds < 12:
        later = []
        for r in waiting:
            score = {}
            for net in sorted({p["net"] for p in by_ref[r]["pins"] if p["net"]}):
                for other in joins[net]:
                    if other in home and other != r:
                        score[home[other]] = score.get(home[other], 0) + (1 / len(joins[net])) * (.1 if net in flags else 1)
            if score:
                home[r] = min(score, key=lambda b: (-score[b], [s["id"] for s in specs].index(b)))
            else:
                later.append(r)
        if len(later) == len(waiting):
            break
        waiting, rounds = later, rounds + 1
    for r in waiting:
        home[r] = specs[-1]["id"]

    blocks = []
    for spec in specs:
        key = spec["id"]
        inside = [p["ref"] for p in parts if home[p["ref"]] == key]
        here = {}
        for r in inside:
            for pin in by_ref[r]["pins"]:
                if pin["net"]:
                    here[pin["net"]] = here.get(pin["net"], 0) + 1
        named = (flags - set(spec.get("wire", []))) | set(spec.get("flag", []))
        block = Block(key, spec["name"], fill(spec.get("does", "")), lambda n, named=named: n not in named)
        for r in inside:
            at = spec["parts"].get(r)
            if at is None:
                continue
            x, y, rot, mirror, side, box = at[0], at[1], 0, False, None, {}
            for word in at[2:]:
                if isinstance(word, dict):
                    box = word
                elif isinstance(word, int):
                    rot = word
                elif word == "mirror":
                    mirror = True
                else:
                    side = word
            s = make(by_ref[r], box).move(x, y, rot, mirror)
            two = len(s.pins) == 2 and s.box[2] - s.box[0] < 4
            side = side or ("r" if two and rot % 180 or by_ref[r]["sym"] == "transistor" else "s")
            block.add(s, {p["name"]: p["net"] for p in by_ref[r]["pins"]}, by_ref[r]["shown"], side)
        for net, ports in spec.get("ports", {}).items():
            if net in here:
                for x, y, way in ports:
                    block.tags.append(Tag(net, x, y, {"l": (-1, 0), "r": (1, 0), "u": (0, -1), "d": (0, 1)}[way], True))

        block.via = {net: [tuple(p) for p in points] for net, points in spec.get("via", {}).items()}
        block.bounds = [0, 0, WIDTH, int(max([b[3] for b in block.solid()] + [4])) + 8]
        new = [r for r in inside if r not in spec["parts"]]
        # Names at pins come first, so that no wire runs where a name has to stand.
        def name_pins():
            done = {(t.x, t.y) for t in block.tags}
            told = {t.net for t in block.tags if t.port}
            for s, name, net, x, y, dx, dy in block.pins():
                if net and (x, y) not in done and (not block.wires_here(net) or here[net] < 2 and net not in told and joins[net] - set(inside)):
                    block.tag_pin(net, x, y, (dx, dy))
        name_pins()
        block.best_route()
        new.sort(key=lambda r: (-len(by_ref[r]["pins"]), [p["ref"] for p in parts].index(r)))
        for r in new:
            place_auto(block, by_ref[r], {})
            block.bounds[3] = int(max(b[3] for b in block.solid())) + 8
            name_pins()
            block.best_route(2)
        if new:
            block.best_route()
        # A net that goes on in another block has to say so here.
        for net in sorted(here):
            if joins[net] - set(inside) and not any(t.net == net for t in block.tags):
                spot = block.find_spot(net)
                if spot:
                    block.tags.append(Tag(net, spot[1], spot[2], spot[3], True))
                    block.best_route()
        # Where no way was found, the net's name stands at the pin, and the wires find their way round the name.
        for _ in range(4):
            told = {(t.net, t.x, t.y) for t in block.tags}
            for net, (x, y) in block.alone:
                ends = [p for p in block.pins() if p[2] == net]
                here_ = [p for p in ends if (p[3], p[4]) == (x, y)]
                if here_ and (net, x, y) not in told:
                    block.tag_pin(net, x, y, (here_[0][5], here_[0][6]))
                if not any(t.net == net and (t.x, t.y) != (x, y) for t in block.tags):
                    rest = [p for p in ends if (p[3], p[4]) != (x, y)]
                    if rest:
                        block.tag_pin(net, rest[0][3], rest[0][4], (rest[0][5], rest[0][6]))
            if told == {(t.net, t.x, t.y) for t in block.tags}:
                break
            block.best_route()
        blocks.append(finish(block, joins, set(inside)))
    return blocks


def finish(block, joins, inside):
    """Moves the block's drawing under its heading and writes it out as plain lists."""
    boxes = block.solid() + [(x, y, x, y) for x, y in block.used] + [(p[3], p[4], p[3], p[4]) for p in block.pins()]
    x0, y0 = min(b[0] for b in boxes), min(b[1] for b in boxes)
    x1, y1 = max(b[2] for b in boxes), max(b[3] for b in boxes)
    pad = 1.6
    width = max(x1 - x0 + 2 * pad, 30)
    says = wrap(block.says, SAYS, width - 2 * pad)
    head = pad + HEAD + (.7 + len(says) * SAYS * 1.4 if says else 0) + 1.2
    dx = (width - (x1 - x0)) / 2 - x0
    dy = head - y0
    r = lambda v: round(v + 0.0, 3)

    def points(ps):
        return [r(v) for p in ps for v in (p[0] + dx, p[1] + dy)]

    made = []
    for s in block.symbols:
        ops = []
        for op in s.ops:
            if op[0] in "lf":
                ops.append([op[0]] + points(op[1]))
            elif op[0] == "c":
                ops.append(["c", r(op[1] + dx), r(op[2] + dy), op[3]])
            else:
                ops.append(["r", r(op[1] + dx), r(op[2] + dy), r(op[3] + dx), r(op[4] + dy)])
        made.append({
            "ref": s.ref, "box": points([s.box[:2], s.box[2:]]), "ops": ops,
            "texts": [[r(t[0] + dx), r(t[1] + dy), t[2], t[3], t[4], t[5]] for t in s.texts],
            "pins": [[n, s.nets.get(n), r(x + dx), r(y + dy), ux, uy] for n, (x, y, ux, uy) in s.pins.items()],
        })
    wires = {}
    for (x, y), nets in sorted(block.used.items()):
        for net, ways in nets.items():
            w = wires.setdefault(net, {"net": net, "lines": [], "dots": []})
            pin_here = sum(1 for p in block.pins() if (p[3], p[4]) == (x, y)) + sum(1 for t in block.tags if (t.x, t.y) == (x, y))
            if len(ways) + pin_here >= 3:
                w["dots"].append([r(x + dx), r(y + dy)])
            for d, back in ((0, 2), (1, 3)):       # each straight run once, from its first point
                if d in ways and back not in ways:
                    ux, uy = WAYS[d]
                    ex, ey = x, y
                    while d in block.used[(ex, ey)][net]:
                        ex, ey = ex + ux, ey + uy
                    w["lines"].append(points([(x, y), (ex, ey)]))
    tags = []
    for t in block.tags:
        tags.append({"net": t.net, "at": points([(t.x, t.y)]), "way": list(t.way), "box": points([t.box[:2], t.box[2:]]),
                     "ground": t.ground, "goes": bool(joins.get(t.net, set()) - inside)})
    return {"id": block.key, "name": block.name, "says": says, "w": r(width), "h": r(y1 + dy + pad), "head": r(head),
            "symbols": made, "wires": [wires[n] for n in sorted(wires)], "tags": tags}
