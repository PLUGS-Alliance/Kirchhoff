#!/usr/bin/env python3
"""Scores the checks on boards that are known to be good or bad, and counts a false alarm as it counts a miss.

    python3 tests/score.py SERVER [PAIRS]

The proofs say that a board which passes keeps the rules. They don't say that a board which keeps the rules passes: a
checker that refused every board would break no proof. So this is where that shows.

  miss         a bad board that the server accepts
  false alarm  a good board that the server refuses

The score is 1, less the share of bad boards missed, less the share of good boards refused, and never under 0. To refuse
everything scores 0, and so does to accept everything. The score of the whole is the lowest of the four sets, so that a
good set can't hide a bad one.

Two false alarms are known. They count against the score like any other, but they don't fail the test:

  corners  where a 45 degree track ends near a plate's corner, the check can ask for 0.031 mm more than the distance
  holes    copper on a fused net that only a part's hole joins to its pad is refused, even where it carries nothing,
           because the tool can't say how much the wall of a hole carries

No label comes from the server. There are four sets:

  limits   two pieces of copper exactly at their distance, and 1 nm closer, for each two kinds of net
  shapes   PAIRS random pairs (default 2000) near their limit, with the distance worked out here in whole numbers
  boards   the example turned, mirrored, moved and with its edits in another order, which leaves a good board good,
           and the same with one fault put in, which leaves it bad
  nudged   the example with some edges of its mains plates moved at random, judged by `keeps` below, a second and slower
           way to check the rules that shares no code with the server
"""

import itertools
import pathlib
import random
import re
import sys
import tempfile
from fractions import Fraction

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "example")]
from client import Refused, Server  # noqa: E402
from switched_load import draw  # noqa: E402

MM = 1_000_000
KINDS = ["live", "rectified", "divided", "neutral", "hot", "earth", "low"]
# The distances in mm, written down a second time from the rules and not read from the code.
APART = {
    "live": dict(live=3, rectified=1.5, divided=1.5, neutral=3, hot=3, earth=3, low=6),
    "rectified": dict(rectified=1.5, divided=1.5, neutral=3, hot=1.5, earth=3, low=6),
    "divided": dict(divided=1.5, neutral=1.5, hot=1.5, earth=3, low=6),
    "neutral": dict(neutral=0.25, hot=0.25, earth=3, low=6),
    "hot": dict(hot=0.25, earth=3, low=6),
    "earth": dict(earth=3, low=6),
    "low": dict(low=0.25),
}


def apart(a, b):
    return round((APART[a].get(b) or APART[b][a]) * MM)


def edge(a):
    return MM if a == "low" else 3 * MM


def through(a, b):
    """Whether the distance counts through the board."""
    return (a == "low") != (b == "low")


def mm(nm):
    return f"{nm // MM}.{nm % MM:06}"


# ---- Distances, in whole nanometres. A shape is the corners of its middle, and a radius round it.

def spans(corners, axis):
    along = [x * axis[0] + y * axis[1] for x, y in corners]
    return min(along), max(along)


def meet(a, b):
    """Every side of these shapes lies along one of four directions, so these four are enough to tell them apart."""
    for axis in ((1, 0), (0, 1), (1, 1), (1, -1)):
        (a0, a1), (b0, b1) = spans(a, axis), spans(b, axis)
        if a1 < b0 or b1 < a0:
            return False
    return True


def to_side(p, a, b):
    """The square of the distance from a point to a side."""
    (px, py), (ax, ay), (bx, by) = p, a, b
    dx, dy = bx - ax, by - ay
    long = dx * dx + dy * dy
    t = min(max(Fraction((px - ax) * dx + (py - ay) * dy, long), 0), 1) if long else 0
    return (px - ax - t * dx) ** 2 + (py - ay - t * dy) ** 2


def square(a, b):
    if meet(a, b):
        return 0
    return min(to_side(p, q[i], q[i - 1]) for s, q in ((a, b), (b, a)) for p in s for i in range(len(q)))


def plate(x0, y0, x1, y1):
    return dict(tool="add_plate", args=dict(x0=x0, y0=y0, x1=x1, y1=y1),
                corners=[(x0, y0), (x1, y0), (x1, y1), (x0, y1)], radius=0)


def track(x0, y0, x1, y1, width):
    return dict(tool="add_track", args=dict(x0=x0, y0=y0, x1=x1, y1=y1, width=width), corners=[(x0, y0), (x1, y1)], radius=width // 2)


def via(x, y, size):
    return dict(tool="add_via", args=dict(x=x, y=y, size=size, drill=size // 2 - 100_000), corners=[(x, y)], radius=size // 2)


# ---- Asking the server

def verdict(binary, folder, edits, last="describe"):
    """None if the server takes every edit and passes the last call, and its reason otherwise."""
    log = folder / "board.jsonl"
    log.unlink(missing_ok=True)
    with Server(binary, log) as server:
        try:
            for tool, args in edits:
                server.call(tool, **args)
            said = server.call(last)
        except Refused as fault:
            return str(fault)
        return None if last == "describe" or "Every check passes" in said else said


def put(item, net, side="front"):
    args = {key: value / MM for key, value in item["args"].items()}
    return item["tool"], dict(args, net=net, **({} if item["tool"] == "add_via" else dict(side=side)))


def pair(a, b, one, two, side):
    return [("new_board", dict(name="pair", width=100, height=100)), ("add_net", dict(name="A", kind=a)),
            ("add_net", dict(name="B", kind=b)), put(one, "A"), put(two, "B", side)]


# ---- The three sets. Each case is a name, whether the board is good, its edits, and the last call.

def limits():
    for a, b in itertools.combinations_with_replacement(KINDS, 2):
        least = apart(a, b)
        one = plate(40 * MM, 40 * MM, 45 * MM, 50 * MM)
        for side in ("front", "back"):
            for less in (0, 1):
                two = plate(45 * MM + least - less, 40 * MM, 60 * MM, 50 * MM)
                good = less == 0 or (side == "back" and not through(a, b))
                yield f"{a} and {b}, {side}, {mm(least - less)} mm", good, pair(a, b, one, two, side), "describe"
        if not through(a, b):
            yield f"{a} across {b} on the other face", True, pair(a, b, one, one, "back"), "describe"
    for a in KINDS:
        for less in (0, 1):
            for name, at in (("left", (edge(a) - less, 40 * MM, 50 * MM, 50 * MM)), ("top", (40 * MM, edge(a) - less, 50 * MM, 50 * MM)),
                             ("right", (40 * MM, 40 * MM, 100 * MM - edge(a) + less, 50 * MM)),
                             ("bottom", (40 * MM, 40 * MM, 50 * MM, 100 * MM - edge(a) + less))):
                yield (f"{a} {mm(edge(a) - less)} mm from the {name} edge", less == 0,
                       [("new_board", dict(name="edge", width=100, height=100)), ("add_net", dict(name="A", kind=a)), put(plate(*at), "A")], "describe")


def shape(rng, x, y):
    size = lambda low, high: rng.randrange(low, high)  # noqa: E731
    which = rng.choice(["plate", "level", "upright", "slant", "slant", "via"])
    if which == "plate":
        return which, plate(x, y, x + size(MM, 8 * MM), y + size(MM, 8 * MM))
    if which == "via":
        return which, via(x, y, 2 * size(400_000, MM))
    long, width = size(MM, 8 * MM), 2 * size(100_000, MM)
    dx, dy = dict(level=(1, 0), upright=(0, 1), slant=(1, rng.choice([1, -1])))[which]
    return which, track(x, y, x + dx * long, y + dy * long, width)


def shapes(rng, pairs):
    """Pairs whose gap is within 0.5 mm of the limit, as many good as bad."""
    wanted = {True: pairs - pairs // 2, False: pairs // 2}
    while any(wanted.values()):
        a, b = rng.choice(KINDS), rng.choice(KINDS)
        side = "back" if through(a, b) and rng.random() < 0.3 else "front"
        kind_one, one = shape(rng, 45 * MM, 45 * MM)
        kind_two, two = shape(rng, rng.randrange(25 * MM, 70 * MM), rng.randrange(25 * MM, 70 * MM))
        if side == "back" and "via" in (kind_one, kind_two):
            continue
        least, both = apart(a, b), one["radius"] + two["radius"]
        far = square(one["corners"], two["corners"])
        if not max(0, least + both - MM // 2) ** 2 <= far <= (least + both + MM // 2) ** 2:
            continue
        good = far >= (least + both) ** 2
        if not wanted[good]:
            continue
        wanted[good] -= 1
        over = float(far) ** 0.5 - least - both
        # Measured at 0.0307 mm, over widths of 0.2 to 4 mm, three distances and every 5 degrees.
        known = {"plate", "slant"} == {kind_one, kind_two} and 0 <= over <= 0.035 * MM
        name = f"{'[known] ' if known else ''}{a} {kind_one} and {b} {kind_two}, {side}, {over / MM:+.4f} mm from the limit"
        yield name, good, pair(a, b, one, two, side), "describe"


def recorded():
    """The example as a list of edits, each part with a footprint of its own that already has its turn."""
    edits = []
    draw(lambda tool, /, **args: edits.append((tool, args)))
    prints = {args["name"]: args["pads"] for tool, args in edits if tool == "define_footprint"}
    turns = {args["part"]: args.get("turn", 0) // 90 for tool, args in edits if tool == "place_part"}
    whole = []
    for tool, args in edits:
        args = dict(args)
        if tool == "define_footprint":
            continue
        if tool == "add_part":
            pads = []
            for pad in prints[args["footprint"]]:
                pad = dict(pad)
                for _ in range(turns[args["name"]]):
                    pad.update(x=pad["y"], y=-pad["x"], w=pad["h"], h=pad["w"])
                pads.append(pad)
            args["footprint"] = "of-" + args["name"]
            whole.append(("define_footprint", dict(name=args["footprint"], pads=pads)))
        if tool == "place_part":
            args.pop("turn", None)
        whole.append((tool, args))
    return whole


def moved(edits, flip, mirror, dx, dy):
    """The same board across its diagonal, mirrored, and moved on a board that is larger by as much."""
    size = next(args for tool, args in edits if tool == "new_board")
    wide = size["width"]

    def point(x, y, origin=True):
        x = (wide if origin else 0) - x if mirror else x
        x, y = (y, x) if flip else (x, y)
        return (round(x + dx, 6), round(y + dy, 6)) if origin else (round(x, 6), round(y, 6))

    out = []
    for tool, args in edits:
        args = dict(args)
        if tool == "new_board":
            w, h = (args["height"], args["width"]) if flip else (args["width"], args["height"])
            args.update(width=round(w + 2 * dx, 6), height=round(h + 2 * dy, 6))
        elif tool in ("add_plate", "add_track"):
            (x0, y0), (x1, y1) = point(args["x0"], args["y0"]), point(args["x1"], args["y1"])
            if tool == "add_plate":
                (x0, x1), (y0, y1) = sorted((x0, x1)), sorted((y0, y1))
            args.update(x0=x0, y0=y0, x1=x1, y1=y1)
        elif tool == "place_part":
            args["x"], args["y"] = point(args["x"], args["y"])
        elif tool == "define_footprint":
            pads = []
            for pad in args["pads"]:
                x, y = point(pad["x"], pad["y"], origin=False)
                pads.append(dict(pad, x=x, y=y, **(dict(w=pad["h"], h=pad["w"]) if flip else {})))
            args["pads"] = pads
        out.append((tool, args))
    return out


ORDER = ["new_board", "add_net", "define_footprint", "define_device", "add_part", "set_level", "add_path", "place_part"]


def shuffled(rng, edits):
    """Another order that an agent could have drawn it in: each kind of step in its place, and shuffled within."""
    by = {}
    for edit in edits:
        by.setdefault(edit[0] if edit[0] in ORDER else "copper", []).append(edit)
    return [edit for step in [*ORDER, "copper"] for edit in rng.sample(by.get(step, []), len(by.get(step, [])))]


def without(tool, **which):
    """Leaves out the one edit that has these values."""
    def change(edits):
        kept = [e for e in edits if not (e[0] == tool and all(e[1].get(k) == v for k, v in which.items()))]
        assert len(kept) == len(edits) - 1, (tool, which)
        return kept
    return change


def having(tool, which, **new):
    def change(edits):
        hits = [e for e in edits if e[0] == tool and all(e[1].get(k) == v for k, v in which.items())]
        assert len(hits) == 1, (tool, which)
        return [(t, dict(a, **new)) if (t, a) == hits[0] else (t, a) for t, a in edits]
    return change


def pin(device, number, **new):
    def change(edits):
        out = []
        for tool, args in edits:
            if tool == "define_device" and args["name"] == device:
                assert any(p["number"] == number for p in args["pins"])
                args = dict(args, pins=[dict(p, **new) if p["number"] == number else p for p in args["pins"]])
            out.append((tool, args))
        return out
    return change


def more(*extra):
    return lambda edits: edits + list(extra)


def bare(edits):
    """The relay without its two insulated sides."""
    return [(t, dict({k: v for k, v in a.items() if k != "sides"}, pins=[{k: v for k, v in p.items() if k != "side"} for p in a["pins"]]))
            if t == "define_device" and a["name"] == "relay" else (t, a) for t, a in edits]


F1 = dict(part="F1")
LIVE_IN = dict(net="LIVE_IN")
# 15 A needs 4.14 mm, and 16 A needs 4.52 mm. The narrowest mains copper in the example is 4.6 mm wide.
GOOD = {
    "as it is": lambda edits: edits,
    "a fuse of 16 A": having("add_path", F1, fuse_amps=16),
    "a fuse of 10 A": having("add_path", F1, fuse_amps=10),
    "mains copper of exactly 4.14 mm": having("add_plate", LIVE_IN, x0=8.36),
    "a gate that stands 5.3 V": pin("n-mosfet", "1", min_v=-5.3, max_v=5.3),
    "a wider track": having("add_track", dict(net="GATE"), width=0.8),
    "a signal track of 0.1 mm": having("add_track", dict(net="GATE"), width=0.1),
    "a second track along the first": more(("add_track", dict(net="V5", x0=20, y0=48.45, x1=40, y1=48.45, width=0.6))),
    "[known] spare neutral behind live, joined through a hole": more(("add_plate", dict(net="NEUTRAL", x0=5, y0=15, x1=22.02, y1=20, side="back")),
                                ("add_plate", dict(net="NEUTRAL", x0=17.02, y0=5, x1=22.02, y1=20, side="back"))),
}
BAD = {
    "an open in the neutral": without("add_plate", net="NEUTRAL", y0=15),
    "an open in a signal": without("add_track", net="CTRL"),
    "a part that isn't placed": without("place_part", part="R2"),
    "mains copper 0.001 mm too narrow": having("add_plate", LIVE_IN, x0=8.361),
    "a fuse of 20 A": having("add_path", F1, fuse_amps=20),
    "a fuse that nobody names": without("add_path", part="F1"),
    "copper that floats": more(("add_track", dict(net="GND", x0=20, y0=41.75, x1=40, y1=41.75, width=0.5))),
    "live 2.999 mm from neutral": more(("add_plate", dict(net="LIVE_IN", x0=12, y0=20, x1=14.021, y1=26))),
    "low 5.999 mm from live": more(("add_track", dict(net="GND", x0=12, y0=41.749, x1=12, y1=53.53, width=0.5)),
                                   ("add_track", dict(net="GND", x0=12, y0=41.749, x1=40, y1=41.749, width=0.5))),
    "a thin earth": having("add_plate", dict(net="EARTH"), y0=7.75, y1=8.25),
    "a gate that stands 5.2 V": pin("n-mosfet", "1", min_v=-5.2, max_v=5.2),
    "a gate that nothing drives": pin("control-header", "2", role="passive"),
    "a relay with no insulation": bare,
}


def boards(rng):
    edits = recorded()
    for turn, (flip, mirror) in enumerate(itertools.product((False, True), repeat=2)):
        for good, changes in ((True, GOOD), (False, BAD)):
            for name, change in changes.items():
                dx, dy = (0, 0) if turn == 0 else (rng.randrange(20_000) / 1000, rng.randrange(20_000) / 1000)
                at = "as drawn" if turn == 0 else f"{'across, ' if flip else ''}{'mirrored, ' if mirror else ''}moved {dx}, {dy}"
                board = moved(change(edits), flip, mirror, dx, dy)
                yield f"{name}, {at}", good, shuffled(rng, board) if turn else board, "check"


WIDE = 4_140_000  # what 15 A needs


def inside(a, b):
    return b[0] <= a[0] and b[1] <= a[1] and a[2] <= b[2] and a[3] <= b[3]


def keeps(edits):
    """Whether a board like the example keeps the rules: its distances, its widths, its pads and its joints."""
    nm = lambda value: round(value * MM)  # noqa: E731
    size = next(args for tool, args in edits if tool == "new_board")
    kinds = {args["name"]: args["kind"] for tool, args in edits if tool == "add_net"}
    prints = {args["name"]: args["pads"] for tool, args in edits if tool == "define_footprint"}
    names = {args["name"]: {pin["number"]: pin["name"] for pin in args["pins"]} for tool, args in edits if tool == "define_device"}
    places = {args["part"]: args for tool, args in edits if tool == "place_part"}
    copper, pads, plates = [], [], []
    for tool, args in edits:
        if tool == "add_part":
            place = places[args["name"]]
            for pad in prints[args["footprint"]]:
                x, y, w, h = nm(place["x"]) + nm(pad["x"]), nm(place["y"]) + nm(pad["y"]), nm(pad["w"]), nm(pad["h"])
                net = args["pins"].get(pad["pin"]) or args["pins"][names[args["device"]][pad["pin"]]]
                box = (x - w // 2, y - h // 2, x + w // 2, y + h // 2)
                copper.append((net, [(x, y)], w // 2) if pad.get("round") else (net, plate(*box)["corners"], 0))
                if kinds[net] != "low":
                    pads.append((net, box))
        elif tool == "add_plate":
            box = tuple(nm(args[key]) for key in ("x0", "y0", "x1", "y1"))
            copper.append((args["net"], plate(*box)["corners"], 0))
            plates.append((args["net"], box))
        elif tool == "add_track":
            copper.append((args["net"], [(nm(args["x0"]), nm(args["y0"])), (nm(args["x1"]), nm(args["y1"]))], nm(args["width"]) // 2))
    for net, corners, radius in copper:
        off = edge(kinds[net]) + radius
        if any(x < off or y < off or nm(size["width"]) < x + off or nm(size["height"]) < y + off for x, y in corners):
            return False
    for (a, one, ra), (b, two, rb) in itertools.combinations(copper, 2):
        if a != b and square(one, two) < (apart(kinds[a], kinds[b]) + ra + rb) ** 2:
            return False
    if any(min(x1 - x0, y1 - y0) < WIDE for _, (x0, y0, x1, y1) in plates):
        return False
    for net in {net for net, _ in pads}:
        ours = [box for n, box in plates if n == net]
        group = {k: k for k in range(len(ours))}
        for _ in ours:
            for i, j in itertools.combinations(range(len(ours)), 2):
                a, b = ours[i], ours[j]
                shared = min(a[2], b[2]) - max(a[0], b[0]), min(a[3], b[3]) - max(a[1], b[1])
                if min(shared) >= 10_000 and max(shared) >= WIDE:
                    group[i] = group[j] = min(group[i], group[j])
        on = [{group[k] for k, box in enumerate(ours) if inside(pad, box)} for n, pad in pads if n == net]
        # Each pad lies whole on a plate, the same joined plates carry them all, and no plate is left over.
        if not set.intersection(*on) or len(set(group.values())) != 1:
            return False
    return True


def nudged(rng, wanted):
    whole, left = recorded(), {True: wanted // 2, False: wanted // 2}
    mains = [k for k, (tool, _) in enumerate(whole) if tool == "add_plate"]
    while any(left.values()):
        edits, said = list(whole), []
        for k in rng.sample(mains, rng.choice([1, 1, 2, 3])):
            side, by = rng.choice(["x0", "y0", "x1", "y1"]), rng.randrange(-1200, 1201) / 1000
            edits[k] = ("add_plate", dict(edits[k][1], **{side: round(edits[k][1][side] + by, 3)}))
            said.append(f"{edits[k][1]['net']} {side} by {by}")
        good = keeps(edits)
        if left[good]:
            left[good] -= 1
            yield "; ".join(said), good, edits, "check"


# ---- The score

def score(tally):
    """1, less the share of bad boards missed, less the share of good boards refused."""
    good, bad, misses, alarms = tally
    return max(Fraction(0), 1 - Fraction(misses, bad) - Fraction(alarms, good))


def main():
    binary = sys.argv[1]
    pairs = int(sys.argv[2]) if len(sys.argv) > 2 else 2000
    rng = random.Random(19)
    sets, wrong = {}, []
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        for title, cases in (("limits", limits()), ("shapes", shapes(rng, pairs)), ("boards", boards(rng)),
                             ("nudged", nudged(rng, 600))):
            tally = sets[title] = [0, 0, 0, 0]
            for name, good, edits, last in cases:
                why = verdict(binary, folder, edits, last)
                tally[0 if good else 1] += 1
                if good and why is not None:
                    tally[3] += 1
                    wrong.append((title, "false alarm", name, why))
                if not good and why is None:
                    tally[2] += 1
                    wrong.append((title, "miss", name, "accepted"))
    for title, kind, name, why in wrong[:40]:
        print(f"{kind:11}  {title}: {name}: {re.sub(chr(10), ' ', why)[:150]}")
    print(f"{'':8}{'good':>6}{'bad':>6}{'misses':>8}{'false alarms':>14}{'score':>8}")
    for title, tally in sets.items():
        print(f"{title:8}{tally[0]:6}{tally[1]:6}{tally[2]:8}{tally[3]:14}{float(score(tally)):8.3f}")
        # What the two lazy checkers would get on these same boards.
        if score([*tally[:2], 0, tally[0]]) or score([*tally[:2], tally[1], 0]):
            sys.exit("FAIL a checker that gives every board the same answer scores above 0")
    print("To refuse every board scores 0 on each set, and so does to accept every board.")
    print(f"Score: {float(min(map(score, sets.values()))):.3f}, the lowest of the four")
    sys.exit(1 if any(not (kind == "false alarm" and name.startswith("[known]")) for _, kind, name, _ in wrong) else 0)


if __name__ == "__main__":
    main()
