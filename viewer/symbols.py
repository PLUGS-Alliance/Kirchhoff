"""The symbols of the schematic, as lines on a grid. One grid step is about the height of a capital letter.

Each symbol is worked out here once, so that the page only has to draw lines, and the tests can look for overlaps.
"""

import math

# The widths of the page's typeface, in parts of the type size. A letter that isn't here counts as 0.62.
WIDE = {
    " ": .28, "!": .29, "%": .92, "&": .73, "(": .30, ")": .30, "+": .61, ",": .21, "-": .36, ".": .21, "/": .39, ":": .21,
    "0": .65, "1": .41, "2": .55, "3": .58, "4": .61, "5": .59, "6": .60, "7": .51, "8": .61, "9": .59,
    "A": .63, "B": .61, "C": .65, "D": .67, "E": .57, "F": .55, "G": .69, "H": .69, "I": .39, "J": .51, "K": .63, "L": .54,
    "M": .82, "N": .69, "O": .71, "P": .59, "Q": .72, "R": .61, "S": .59, "T": .56, "U": .69, "V": .59, "W": .86, "X": .62,
    "Y": .57, "Z": .61, "_": .37, "a": .53, "b": .57, "c": .48, "d": .56, "e": .54, "f": .31, "g": .56, "h": .55, "i": .25,
    "j": .24, "k": .49, "l": .26, "m": .84, "n": .55, "o": .55, "p": .57, "q": .57, "r": .35, "s": .47, "t": .33, "u": .54,
    "v": .46, "w": .68, "x": .48, "y": .45, "z": .46,
}

REF, VALUE, PIN, TAG = 1.2, 1.1, 1.0, 1.1


def wide(text, size):
    """How wide a text is, with a little to spare for semibold."""
    return sum(WIDE.get(c, .62) for c in text) * size * 1.05


def arc(cx, cy, r, a0, a1, steps=8):
    out = []
    for i in range(steps + 1):
        a = math.radians(a0 + (a1 - a0) * i / steps)
        out.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    return out


def humps(x0, x1, y, n, up=True):
    """A coil along x: `n` half circles between x0 and x1."""
    r = (x1 - x0) / n / 2
    out = []
    for i in range(n):
        cx = x0 + r * (2 * i + 1)
        out += arc(cx, y, r, 180, 360 if up else 0, 8)
    return out


class Symbol:
    """One part on a sheet: its lines, its pins, the box that wires keep out of, and its words."""

    def __init__(self, ref):
        self.ref = ref
        self.ops = []     # ["l", points], ["f", points], ["c", x, y, r], ["r", x0, y0, x1, y1]
        self.pins = {}    # name -> (x, y, dx, dy), the place where a wire joins and the way out
        self.box = None
        self.texts = []   # (x, y, size, anchor, text, class)
        self.slots = None

    def line(self, *points):
        self.ops.append(["l", list(points)])

    def fill(self, *points):
        self.ops.append(["f", list(points)])

    def move(self, x, y, rot=0, mirror=False):
        def point(p):
            px, py = p
            if mirror:
                px = -px
            for _ in range(rot // 90 % 4):
                px, py = -py, px
            return (px + x, py + y)

        def way(dx, dy):
            if mirror:
                dx = -dx
            for _ in range(rot // 90 % 4):
                dx, dy = -dy, dx
            return dx, dy

        ops = []
        for op in self.ops:
            if op[0] in "lf":
                ops.append([op[0], [point(p) for p in op[1]]])
            elif op[0] == "c":
                cx, cy = point((op[1], op[2]))
                ops.append(["c", cx, cy, op[3]])
            else:
                (ax, ay), (bx, by) = point((op[1], op[2])), point((op[3], op[4]))
                ops.append(["r", min(ax, bx), min(ay, by), max(ax, bx), max(ay, by)])
        self.ops = ops
        self.pins = {k: point(v[:2]) + way(*v[2:]) for k, v in self.pins.items()}
        (ax, ay), (bx, by) = point(self.box[:2]), point(self.box[2:])
        self.box = (min(ax, bx), min(ay, by), max(ax, bx), max(ay, by))
        swap = {"l": "r", "r": "l"} if mirror else {}
        self.texts = [(*point(t[:2]), t[2], swap.get(t[3], t[3]), *t[4:]) for t in self.texts]
        return self

    def name(self, value, side):
        """Puts the reference and the value beside the symbol: r(ight), l(eft), a(bove), b(elow) or s(plit)."""
        x0, y0, x1, y1 = self.box
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        ref, gap = self.ref, .35
        if side == "s":
            self.texts.append((cx, y0 - gap - REF / 2, REF, "m", ref, "ref"))
            if value:
                self.texts.append((cx, y1 + gap + VALUE / 2, VALUE, "m", value, "value"))
        elif side in "rl":
            x, anchor = (x1 + gap, "l") if side == "r" else (x0 - gap, "r")
            if value:
                self.texts.append((x, cy - .68, REF, anchor, ref, "ref"))
                self.texts.append((x, cy + .68, VALUE, anchor, value, "value"))
            else:
                self.texts.append((x, cy, REF, anchor, ref, "ref"))
        else:
            rows = [(ref, REF, "ref")] + ([(value, VALUE, "value")] if value else [])
            y = y1 + gap + REF / 2 if side == "b" else y0 - gap - REF / 2 - (len(rows) - 1) * 1.36
            for text, size, kind in rows:
                self.texts.append((cx, y, size, "m", text, kind))
                y += 1.36


def text_box(text):
    x, y, size, anchor, said, _ = text
    w = wide(said, size)
    x0 = x if anchor == "l" else x - w if anchor == "r" else x - w / 2
    return (x0, y - size * .5, x0 + w, y + size * .5)


# ---- two pins ----

def _two(ref, names, half_w, half_h):
    s = Symbol(ref)
    s.pins = {names[0]: (-2, 0, -1, 0), names[1]: (2, 0, 1, 0)}
    s.box = (-half_w, -half_h, half_w, half_h)
    return s


def resistor(ref, names):
    s = _two(ref, names, 1.2, .5)
    points = [(-2, 0), (-1.2, 0)]
    for i in range(6):
        points.append((-1 + .4 * i, -.45 if i % 2 == 0 else .45))
    s.line(*points, (1.2, 0), (2, 0))
    return s


def capacitor(ref, names):
    s = _two(ref, names, .5, .9)
    s.line((-2, 0), (-.25, 0))
    s.line((2, 0), (.25, 0))
    s.line((-.25, -.85), (-.25, .85))
    s.line((.25, -.85), (.25, .85))
    if names[0] == "+":
        s.line((-1.15, -.7), (-.55, -.7))
        s.line((-.85, -1), (-.85, -.4))
    return s


def coil(ref, names):
    s = _two(ref, names, 1.4, .6)
    s.line((-2, 0), (-1.4, 0), *humps(-1.4, 1.4, 0, 4), (2, 0))
    return s


def diode(ref, names, light=False):
    """The current goes from the anode at the left to the cathode at the right."""
    k, a = names
    s = Symbol(ref)
    s.pins = {a: (-2, 0, -1, 0), k: (2, 0, 1, 0)}
    s.box = (-.8, -.75, .8, .75)
    s.line((-2, 0), (-.6, 0))
    s.line((.6, 0), (2, 0))
    s.fill((-.6, -.7), (-.6, .7), (.6, 0))
    s.line((.6, -.7), (.6, .7))
    if light:
        for d in (0, .55):
            s.line((-.1 + d, -.85), (.4 + d, -1.5))
            s.line((.1 + d, -1.4), (.4 + d, -1.5), (.42 + d, -1.18))
        s.box = (-.8, -1.5, 1, .75)
    return s


def fuse(ref, names):
    s = _two(ref, names, 1.3, .5)
    s.ops.append(["r", -1.3, -.45, 1.3, .45])
    s.line((-2, 0), (2, 0))
    return s


def varistor(ref, names):
    s = _two(ref, names, 1.2, .75)
    s.ops.append(["r", -1.2, -.45, 1.2, .45])
    s.line((-2, 0), (-1.2, 0))
    s.line((2, 0), (1.2, 0))
    s.line((-1.2, .75), (-.7, .75), (.7, -.75))
    return s


def thermistor(ref, names):
    s = varistor(ref, names)
    s.ops[-1] = ["l", [(-1.2, .8), (-.8, .8), (.8, -.8)]]
    return s


def crystal(ref, names):
    s = _two(ref, names, .8, .95)
    s.ops.append(["r", -.35, -.9, .35, .9])
    s.line((-2, 0), (-.7, 0))
    s.line((2, 0), (.7, 0))
    s.line((-.7, -.7), (-.7, .7))
    s.line((.7, -.7), (.7, .7))
    return s


def plain_two(ref, names):
    s = _two(ref, names, 1.3, .5)
    s.ops.append(["r", -1.3, -.5, 1.3, .5])
    s.line((-2, 0), (-1.3, 0))
    s.line((2, 0), (1.3, 0))
    return s


# ---- three pins and more ----

def transistor(ref, g, d, s_):
    s = Symbol(ref)
    s.pins = {g: (-2, 0, -1, 0), d: (0, -2, 0, -1), s_: (0, 2, 0, 1)}
    s.box = (-1.1, -1.2, 1.25, 1.2)
    s.line((-2, 0), (-1, 0))
    s.line((-1, -.75), (-1, .75))
    for y in (-.7, 0, .7):
        s.line((-.62, y - .25), (-.62, y + .25))
    s.line((-.62, -.7), (0, -.7), (0, -2))
    s.line((-.62, 0), (0, 0), (0, 2))
    s.line((-.62, .7), (0, .7))
    s.fill((-.6, 0), (-.2, -.2), (-.2, .2))
    s.line((0, -1.1), (.85, -1.1), (.85, 1.1), (0, 1.1))
    s.fill((.85, -.3), (.55, .25), (1.15, .25))
    s.line((.55, -.3), (1.15, -.3))
    return s


def transformer(ref, sides):
    """The first side stands at the left, and the others at the right, one under another."""
    s = Symbol(ref)

    def coil_down(x, y0, out):
        return [(x + p[1] * out, y0 + p[0]) for p in humps(0, 4, 0, 5)]

    a, b = sides[0]
    s.pins[a], s.pins[b] = (-3, -2, -1, 0), (-3, 2, -1, 0)
    s.line((-3, -2), *coil_down(-.8, -2, -1), (-3, 2))
    y = -2
    for a, b in sides[1:]:
        s.pins[a], s.pins[b] = (3, y, 1, 0), (3, y + (4 if y < 0 else 2), 1, 0)
        if y < 0:
            s.line((3, y), *coil_down(.8, y, 1), (3, y + 4))
            y += 6
        else:
            s.line((3, y), *[(.8 + p[1], y + p[0]) for p in humps(0, 2, 0, 3)], (3, y + 2))
            y += 4
    low = max(p[1] for p in s.pins.values())
    s.line((-.17, -2.2), (-.17, low + .2))
    s.line((.17, -2.2), (.17, low + .2))
    s.box = (-2, -2.4, 2, low + .4)
    return s


def choke(ref, sides):
    s = Symbol(ref)
    for (a, b), y, up in ((sides[0], -2, False), (sides[1], 2, True)):
        s.pins[a], s.pins[b] = (-3, y, -1, 0), (3, y, 1, 0)
        s.line((-3, y), (-1.8, y), *humps(-1.8, 1.8, y, 4, up), (1.8, y), (3, y))
    s.line((-1.8, -.3), (1.8, -.3))
    s.line((-1.8, .3), (1.8, .3))
    s.box = (-2, -2.3, 2, 2.3)
    return s


def relay(ref, coil_names, contacts):
    s = Symbol(ref)
    a, b = coil_names
    s.pins[a], s.pins[b] = (-3, -2, 0, -1), (-3, 2, 0, 1)
    s.ops.append(["r", -4, -.8, -2, .8])
    s.line((-4, .8), (-2, -.8))
    s.line((-3, -2), (-3, -.8))
    s.line((-3, 2), (-3, .8))
    x = 1
    for names in contacts:
        p, q = names[0], names[1]
        s.pins[p], s.pins[q] = (x, -2, 0, -1), (x, 2, 0, 1)
        s.line((x, -2), (x, -.9))
        s.line((x, 2), (x, .9), (x - .9, -.8))
        s.ops.append(["c", x, -.9, .14])
        s.line((x - .45, 0), (x - 1.1, 0))
        if len(names) > 2:
            s.pins[names[2]] = (x + 2, -2, 0, -1)
            s.line((x + 2, -2), (x + 2, -.9), (x + 1, -.9))
            x += 2
        x += 3
    s.box = (-4.2, -1.2, x - 2.2, 1.2)
    return s


def chip(ref, left, right, width=None):
    """A box with a name at each pin. An empty name is a gap."""
    s = Symbol(ref)
    longest = lambda names: max([wide(n, PIN) for n in names] + [0])
    need = longest(left) + longest(right) + 1.6
    w = max(width or 0, math.ceil(need / 2) * 2, 4)
    rows = max(len(left), len(right), 1)
    half = w / 2
    for names, side in ((left, -1), (right, 1)):
        for i, name in enumerate(names):
            if not name:
                continue
            y = i * 2
            s.pins[name] = (side * (half + 1), y, side, 0)
            s.line((side * (half + 1), y), (side * half, y))
            s.texts.append((side * (half - .4), y, PIN, "l" if side < 0 else "r", name, "pin"))
    s.ops.insert(0, ["r", -half, -1.2, half, (rows - 1) * 2 + 1.2])
    s.box = (-half, -1.2, half, (rows - 1) * 2 + 1.2)
    return s
