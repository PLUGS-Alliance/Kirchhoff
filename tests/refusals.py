#!/usr/bin/env python3
"""Tries what an agent might get wrong, and checks that each try is refused by name and changes nothing.

    python3 tests/refusals.py SERVER
"""

import json
import pathlib
import re
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "example")]
from client import Refused, Server  # noqa: E402
from switched_load import draw  # noqa: E402

binary = sys.argv[1]
passed = 0


def check(name, good, detail=""):
    global passed
    if not good:
        sys.exit(f"FAIL {name}: {detail}")
    passed += 1
    print(f"ok   {name}")


def refused(server, title, words, tool, /, **args):
    """The call has to be refused with these words, and the board has to stay as it was."""
    before = server.call("describe")
    try:
        said = server.call(tool, **args)
    except Refused as fault:
        check(title, words in str(fault), f"refused, but with: {fault}")
    else:
        check(title, False, f"accepted: {said}")
    check(f"{title}: nothing changed", server.call("describe") == before)


def opened(path):
    """Draws the whole example in a new file."""
    server = Server(binary, path)
    draw(server.call)
    return server


with tempfile.TemporaryDirectory() as folder:
    folder = pathlib.Path(folder)

    # A finished board, and edits that would break it.
    with opened(folder / "a.jsonl") as server:
        check("the example passes", "Every check passes" in server.call("check"))
        refused(server, "spacing, live to neutral, 2.999 mm", "spacing: plate17 on LIVE_IN and plate2 on NEUTRAL",
                "add_plate", net="LIVE_IN", x0=12, y0=20, x1=14.021, y1=26)
        refused(server, "spacing, live to low, 5.999 mm", "spacing:",
                "add_track", net="GND", x0=20, y0=41.749, x1=40, y1=41.749, width=0.5)
        refused(server, "spacing, on the other face", "spacing:",
                "add_track", net="GND", x0=20, y0=17, x1=40, y1=17, width=0.5, side="back")
        refused(server, "spacing, a via under mains", "spacing:", "add_via", net="GND", x=40, y=17, size=0.8, drill=0.4)
        refused(server, "a short", "spacing:", "add_plate", net="LOAD", x0=40, y0=24, x1=50, y1=34)
        refused(server, "edge, live at 2.999 mm", "edge:", "add_plate", net="LOAD", x0=66.54, y0=2.999, x1=71.54, y1=9)
        refused(server, "edge, low at 0.999 mm", "edge:",
                "add_track", net="GND", x0=12, y0=58.751, x1=20, y1=58.751, width=0.5)
        refused(server, "off the board", "off the board", "place_part", part="J1", x=-5, y=8)
        refused(server, "past the right edge", "edge:", "place_part", part="J1", x=70, y=8)
        refused(server, "a part moved into mains", "spacing:", "place_part", part="J3", x=40, y=30)
        refused(server, "a pin moved to a net with mains on it", "spacing:", "connect", part="J3", pin="2", net="LOAD")
        refused(server, "a track at 30 degrees", "45 degrees", "add_track", net="GND", x0=12, y0=53, x1=14, y1=54, width=0.5)
        refused(server, "a 45 degree track too close to another net", "spacing:",
                "add_track", net="GND", x0=14, y0=53.53, x1=16.5, y1=51.03, width=0.5)
        refused(server, "half a nanometre", "6 decimals", "place_part", part="J3", x=12.0000005, y=48.45)
        refused(server, "an exponent", "6 decimals", "place_part", part="J3", x=1e-7, y=48.45)
        refused(server, "an unknown net", "there is no net", "add_via", net="NOPE", x=5, y=50, size=1, drill=0.5)
        refused(server, "a name with a quote", "may have only", "add_net", name='A"B', kind="low")
        refused(server, "a value with a quote", "quotes", "add_part", name="R9", device="resistor", value='1"',
                pins={"1": "GND", "2": "V5"})
        refused(server, "a pin left out", "isn't mentioned", "add_part", name="R9", device="resistor", pins={"1": "GND"})
        refused(server, "a pin that isn't there", "has no pin 3", "add_part", name="R9", device="resistor",
                pins={"1": "GND", "2": "V5", "3": "V5"})
        refused(server, "a footprint with other pads", "has a pad 3, and resistor has no pin of that number", "add_part",
                name="R9", device="resistor", footprint="SOT-23", pins={"1": "GND", "2": "V5"})
        refused(server, "a device with no source", "source has to say", "define_device", name="x", source=" ",
                pins=[dict(number="1", role="input")])
        refused(server, "limits with no ground", "needs a ground", "define_device", name="x", source="test",
                pins=[dict(number="1", role="input", max_v=5)])
        refused(server, "ohms with no tolerance", "tolerance is missing", "add_part", name="R9", device="resistor", ohms=10,
                pins={"1": "GND", "2": "V5"})
        refused(server, "an asked pin that names no answer", "names the output", "define_device", name="x", source="test",
                pins=[dict(number="1", role="asked")])
        refused(server, "a level with no reason", "why", "set_level", net="V5", min_v=0, max_v=5, why="")
        refused(server, "a list with one bad edit", "edit 2, add_via: there is no net NOPE", "edits", edits=[
            dict(tool="add_net", args=dict(name="N9", kind="low")), dict(tool="add_via", args=dict(net="NOPE", x=1, y=1, size=1, drill=0.5))])
        refused(server, "a list whose copper is too close", "spacing:", "edits", edits=[
            dict(tool="add_via", args=dict(net="GND", x=40, y=17, size=0.8, drill=0.4))])
        refused(server, "a list in a list", "can't be in a list", "edits", edits=[dict(tool="edits", args=dict(edits=[]))])
        refused(server, "an unknown tool", "there is no tool", "order_board")
        refused(server, "a second board", "already has a board", "new_board", name="b", width=10, height=10)

        # Exactly at the limit is fine: 3 mm from neutral, and 6 mm from mains.
        server.call("add_plate", net="LIVE_IN", x0=12, y0=20, x1=14.02, y1=26)
        check("spacing, live to neutral, exactly 3 mm", True)
        server.call("remove", id="plate17")
        server.call("add_track", net="GND", x0=20, y0=41.75, x1=40, y1=41.75, width=0.5)
        check("spacing, live to low, exactly 6 mm", True)
        refused(server, "copper that floats", "netlist: track18 on GND is joined to no pad", "release")
        server.call("remove", id="track18")
        check("the board passes again", "Every check passes" in server.call("check"))
        check("nothing was written by a refused release", not (folder / "a.kicad_pcb").exists())
        refused(server, "a plate with no corners", "is missing", "add_plate", net="LIVE_IN")

    # Shapes at 45 degrees, the two faces, and a switch's unused contact, on a board of their own.
    with Server(binary, folder / "shapes.jsonl") as server:
        server.call("new_board", name="shapes", width=60, height=60)
        for net, kind in [("A", "low"), ("B", "low"), ("L1", "live"), ("N", "neutral")]:
            server.call("add_net", name=net, kind=kind)
        server.call("add_track", net="A", x0=10, y0=10, x1=20, y1=20, width=0.5)
        # Two tracks side by side at 45 degrees are 1 / 1.41421 of their offset apart, less their width.
        refused(server, "two 45 degree tracks 0.2499 mm apart", "spacing:",
                "add_track", net="B", x0=11.0605, y0=10, x1=21.0605, y1=20, width=0.5)
        server.call("add_track", net="B", x0=11.0608, y0=10, x1=21.0608, y1=20, width=0.5)
        check("two 45 degree tracks 0.2501 mm apart", True)
        refused(server, "a corner 0.245 mm from a 45 degree track", "spacing:",
                "add_plate", net="B", x0=12, y0=15.7, x1=15, y1=18)
        server.call("add_plate", net="B", x0=12, y0=15.76, x1=15, y1=18)
        check("a corner 0.287 mm from a 45 degree track", True)
        # Between two mains nets the board itself is between the faces. Between the mains and the insulated side, the
        # distance counts through the board too.
        server.call("add_plate", net="L1", x0=30, y0=30, x1=50, y1=36)
        refused(server, "neutral beside live on one face", "spacing:", "add_plate", net="N", x0=36, y0=38, x1=42, y1=50)
        server.call("add_plate", net="N", x0=36, y0=24, x1=42, y1=50, side="back")
        check("neutral across live on the other face", True)
        refused(server, "low under live on the other face", "spacing:",
                "add_plate", net="A", x0=44, y0=24, x1=48, y1=50, side="back")
        refused(server, "a net that says it's a switch's contact", "kind has to be", "add_net", name="X", kind="contact")
        server.call("define_device", name="relay", source="test", pins=[
            dict(number=n, role="passive") for n in ("COM", "NO", "NC")])
        server.call("define_footprint", name="relay", pads=[
            dict(pin="COM", x=0, y=0, w=1, h=1), dict(pin="NO", x=-5, y=0, w=1, h=1), dict(pin="NC", x=0, y=-4, w=1, h=1)])
        server.call("add_part", name="K1", device="relay", footprint="relay", pins={"COM": "L1", "NO": "L1", "NC": None})
        server.call("place_part", part="K1", x=50, y=20)
        check("an unused contact 3 mm from its live common", True)
        refused(server, "neutral 2.5 mm from an unused contact", "spacing:",
                "add_plate", net="N", x0=53, y0=15, x1=56, y1=17)

    # Boards that keep their distances, but fail a check of the release.
    def broken(name, words, *edits):
        path = folder / "b.jsonl"
        path.unlink(missing_ok=True)
        with opened(path) as server:
            for tool, args in edits:
                server.call(tool, **args)
            refused(server, name, words, "release")

    broken("an open in the neutral", "share a net, but no copper wide enough joins them", ("remove", dict(id="plate3")))
    broken("an open in a signal", "netlist: pad R1.1 and pad J3.2 (CTRL)", ("remove", dict(id="track12")))
    broken("a part that isn't placed", "netlist: R2.1 has no pad", ("remove", dict(id="R2")))
    broken("a schematic that moved on", "netlist: pad R2.1 and pad J3.2 (CTRL) share a net",
           ("remove", dict(id="track13")), ("connect", dict(part="R2", pin="1", net="CTRL")),
           ("add_track", dict(net="GATE", x0=28.95, y0=50.99, x1=30.5, y1=50.99, width=0.3)),
           ("add_track", dict(net="GATE", x0=30.5, y0=50.99, x1=30.5, y1=49.6, width=0.3)),
           ("add_track", dict(net="GATE", x0=30.5, y0=49.6, x1=35.61, y1=49.6, width=0.3)),
           ("add_track", dict(net="GATE", x0=35.61, y0=49.6, x1=37, y1=50.99, width=0.3)))
    broken("mains copper 0.001 mm too narrow", "current: plate17 on LIVE_IN is too narrow",
           ("remove", dict(id="plate5")), ("add_plate", dict(net="LIVE_IN", x0=8.361, y0=5, x1=12.5, y1=35.5)))
    def corner(y1):
        """Joins the neutral's corner only along x 21 to 22.02 and y 15 to y1."""
        return [("remove", dict(id="plate2")), ("remove", dict(id="plate3")),
                ("add_plate", dict(net="NEUTRAL", x0=21, y0=15, x1=62.02, y1=20)),
                ("add_plate", dict(net="NEUTRAL", x0=17.02, y0=5, x1=22.02, y1=y1))]

    broken("a joint 0.001 mm too narrow", "netlist: pad J2.2 (N) and pad J1.2 (N)", *corner(19.139))
    with opened(folder / "e.jsonl") as server:
        for tool, args in corner(19.14):
            server.call(tool, **args)
        check("a joint exactly wide enough", "Every check passes" in server.call("check"))
    broken("a live net with no fuse", "that no fuse feeds",
           ("add_net", dict(name="LIVE_X", kind="live")),
           ("add_plate", dict(net="LIVE_X", x0=66, y0=35, x1=75, y1=45)))

    # Boards of through-hole parts, each with a way to get round the rule for fuses that an earlier version let through.
    W = 4.14  # what 15 A needs, rounded up to 0.01 mm

    def fused(name, words, parts, paths, copper, nets=("A",)):
        """Draws a board from its pads and plates, and looks at what a release says."""
        path = folder / "f.jsonl"
        path.unlink(missing_ok=True)
        with Server(binary, path) as server:
            call = server.call
            call("new_board", name="f", width=120, height=120)
            for net in ("LIVE_IN", *nets):
                call("add_net", name=net, kind="divided" if net == "S" else "live")
            call("add_net", name="NEUTRAL", kind="neutral")
            call("define_device", name="mains", source="test", ground="N", pins=[
                dict(number="L", role="power_out", min_v=-187, max_v=187), dict(number="N", role="power_return")])
            call("define_device", name="two", source="test", pins=[dict(number="1", role="passive"), dict(number="2", role="passive")])
            call("set_level", net="NEUTRAL", min_v=0, max_v=0, why="the reference")
            for part, device, pins in parts:
                pads = [dict(pin=pin, x=at[0], y=at[1], w=at[2] if len(at) > 2 else 3, h=at[2] if len(at) > 2 else 3,
                             **(dict(drill=1.3) if len(at) == 2 else {})) for pin, (_, at) in pins.items()]
                call("define_footprint", name=f"f{part}", pads=pads)
                more = dict(ohms=1000000, tolerance=1) if part.startswith("R") else {}
                call("add_part", name=part, device=device, footprint=f"f{part}", pins={pin: net for pin, (net, _) in pins.items()}, **more)
                call("place_part", part=part, x=0, y=0)
            for tool, args in paths:
                call(tool, **args)
            for net, x0, y0, x1, y1, *back in copper:
                if min(x1 - x0, y1 - y0) == 0:
                    call("add_track", net=net, x0=x0, y0=y0, x1=x1, y1=y1, width=0.2)
                else:
                    call("add_plate", net=net, x0=x0, y0=y0, x1=x1, y1=y1, **(dict(side="back") if back else {}))
            for tool, args in (("release", {}),):
                try:
                    said = call(tool, **args)
                except Refused as fault:
                    said = str(fault)
            check(name, words in said, said)

    def fuse(part, rating):
        return ("add_path", dict(part=part, a="1", b="2", fuse_amps=rating))

    def branches(second):
        """The mains input, and two fuses that each feed a load."""
        return ([("J1", "mains", dict(L=("LIVE_IN", (10, 50)), N=("NEUTRAL", (10, 80)))),
                 ("F1", "two", {"1": ("LIVE_IN", (30, 40)), "2": ("A", (50, 40))}),
                 ("F2", "two", {"1": ("LIVE_IN", (30, 60)), "2": ("B", (50, 60))}),
                 ("O1", "two", {"1": ("A", (70, 40)), "2": ("NEUTRAL", (90, 40))}),
                 ("O2", "two", {"1": ("B", (70, 60)), "2": ("NEUTRAL", (90, 60))})], [fuse("F1", 10), fuse("F2", second)])

    def plates(live, neutral):
        return [("LIVE_IN", 8, 48, 30, 48 + live), ("LIVE_IN", 28, 38, 28 + live, 62), ("A", 48, 38, 72, 38 + W),
                ("B", 48, 58, 72, 58 + W), ("NEUTRAL", 88, 38, 88 + neutral, 78 + neutral), ("NEUTRAL", 8, 78, 88 + neutral, 78 + neutral)]

    two_loads, ten_and_five = branches(5)
    fused("fuses of 10 and 5 A that share a neutral wide enough for both", "Every check passes", two_loads, ten_and_five,
          plates(W, W), nets=("A", "B"))
    fused("a shared live too narrow for two fuses", "plate1 on LIVE_IN is too narrow", two_loads, ten_and_five,
          plates(3, W), nets=("A", "B"))
    fused("a shared neutral too narrow for two fuses, with no load stated", "on NEUTRAL is too narrow", two_loads, ten_and_five,
          plates(W, 3), nets=("A", "B"))
    fused("two fuses that add up past the copper table", "the fuses that feed LIVE_IN add up to more", two_loads,
          [fuse("F1", 10), fuse("F2", 10.001)], plates(W, W), nets=("A", "B"))
    fused("a load before the fuse", "the mains gets to LIVE_IN with no fuse in between", [
        *two_loads, ("V1", "two", {"1": ("LIVE_IN", (20, 110)), "2": ("NEUTRAL", (40, 110))})], ten_and_five, [], nets=("A", "B"))

    def run(x0=72):
        """One fused load, with space on the neutral for what the tests put there."""
        return [("J1", "mains", dict(L=("LIVE_IN", (10, 10)), N=("NEUTRAL", (10, 62)))),
                ("F1", "two", {"1": ("LIVE_IN", (30, 10)), "2": ("A", (50, 10))}),
                ("O1", "two", {"1": ("A", (70, 10)), "2": ("NEUTRAL", (70, 66.5))})]

    live = [("LIVE_IN", 8, 8, 32, 12.5), ("A", 48, 8, 72, 12.5)]
    # The two neutral plates share 0.4 x 0.4 mm. A small pad lies on that corner, inside both.
    neck = [("NEUTRAL", 8, 60, 40, 64.6), ("NEUTRAL", 39.6, 64.2, 72, 69)]
    fused("a neck of 0.4 mm", "no copper wide enough joins them", run(), [fuse("F1", 15)], live + neck)
    small = [("R1", "two", {"1": ("NEUTRAL", (39.8, 64.4, 0.3)), "2": ("S", (39.8, 56, 0.3))}),
             ("R2", "two", {"1": ("S", (41.8, 56, 0.3)), "2": ("NEUTRAL", (41.8, 66, 0.3))})]
    fused("a neck of 0.4 mm under a pad", "no copper wide enough joins them", run() + small, [fuse("F1", 15)],
          live + neck + [("S", 39.8, 56, 41.8, 56)], nets=("A", "S"))
    faces = [("NEUTRAL", 8, 60, 43, 69), ("NEUTRAL", 37, 60, 60, 69, "back"), ("NEUTRAL", 54, 60, 72, 69)]
    fused("15 A through a via", "doesn't know how much a via can carry", run(),
          [fuse("F1", 15), ("add_via", dict(net="NEUTRAL", x=40, y=62, size=6, drill=0.1)),
           ("add_via", dict(net="NEUTRAL", x=57, y=62, size=6, drill=0.1))], live + faces)
    holes = [("O2", "two", {"1": ("NEUTRAL", (40, 64)), "2": ("NEUTRAL", (57, 64))})]
    fused("15 A to the other face through the holes of a part", "no copper wide enough joins them", run() + holes,
          [fuse("F1", 15)], live + faces)
    fused("the same load on one face", "Every check passes", run() + holes, [fuse("F1", 15)],
          live + [("NEUTRAL", 8, 60, 72, 69)])

    with opened(folder / "g.jsonl") as server:
        refused(server, "a pad with a ring of 0.0995 mm", "0.2 mm wider than its hole", "define_footprint", name="thin",
                pads=[dict(pin="1", x=0, y=0, w=1, h=1, drill=0.801)])
        refused(server, "a plate of 1 nm", "0.1 mm wide", "add_plate", net="GND", x0=12, y0=53.3, x1=32, y1=53.300001)
        refused(server, "a path across the insulation of a relay", "two sides", "add_path", part="K1", a="A1", b="11")
        refused(server, "a place past the numbers", "within 2000 mm", "add_via", net="GND", x=2000.1, y=5, size=1, drill=0.5)
        server.call("add_part", name="F9", device="fuse", value="1 A", pins={"1": "LOAD", "2": "LOAD"})
        refused(server, "a fuse with both ends on one net", "does nothing", "add_path", part="F9", a="1", b="2", fuse_amps=1)
    # An earth that nobody mentions has to carry the fuse's current all the same.
    broken("a thin earth track", "track17 on EARTH is too narrow", ("remove", dict(id="plate1")),
           ("add_track", dict(net="EARTH", x0=29.04, y0=8, x1=50.48, y1=8, width=0.5)))

    # The schematic alone, before there is any copper.
    mcu = dict(name="mcu", source="test", ground="4", supply="1", pins=[
        dict(number="1", name="VDD", role="power_in", min_v=3, max_v=3.6),
        dict(number="2", name="EN", role="input", min_v=-0.3, max_v=3.6),
        dict(number="3", name="TX", role="output"), dict(number="4", name="GND", role="power_in"),
        dict(number="5", name="SENSE", role="input", min_v=-0.1, max_v=0.1)])
    meter = dict(name="meter", source="test", ground="3", supply="1", pins=[
        dict(number="1", name="VDD", role="power_in"), dict(number="2", name="RX", role="asked", answers="TX", min_v=-0.3, max_v=3.6),
        dict(number="3", name="GND", role="power_in"), dict(number="4", name="NC", role="unused"),
        dict(number="5", name="TX", role="tri_state")])
    supply = dict(name="supply", source="test", ground="2", pins=[
        dict(number="1", name="OUT", role="power_out", min_v=3.2, max_v=3.4), dict(number="2", name="GND", role="power_return")])
    coupler = dict(name="coupler", source="test", sides=[dict(name="led"), dict(name="out")], pins=[
        dict(number="1", name="A", role="passive", side="led"), dict(number="2", name="K", role="passive", side="led"),
        dict(number="3", name="E", role="passive", side="out"), dict(number="4", name="C", role="pulls", side="out")])
    two = [dict(number="1", role="passive"), dict(number="2", role="passive")]

    def schematic(name, words, **change):
        """A small circuit that passes, with one thing changed."""
        path = folder / "s.jsonl"
        path.unlink(missing_ok=True)
        made = dict(
            en="HELD", rx="TX", nc=None, sense="S2", upper=470000, vdd="V33", extra=[], vdd_kind="low", tx="TX", reply="SPARE")
        made.update(change)
        with Server(binary, path) as server:
            call = server.call
            call("new_board", name="s", width=50, height=50)
            for net, kind in [("V33", made["vdd_kind"]), ("GND", made["vdd_kind"]), ("HELD", made["vdd_kind"]),
                              ("TX", made["vdd_kind"]), ("S1", made["vdd_kind"]), ("S2", made["vdd_kind"]), ("AC", made["vdd_kind"]),
                              ("FAR", "live"), ("SPARE", made["vdd_kind"])]:
                call("add_net", name=net, kind=kind)
            for device in (mcu, meter, supply, coupler, dict(name="r", source="test", pins=two),
                           dict(name="c", source="test", capacitor=True, pins=two)):
                call("define_device", **device)
            call("add_part", name="U1", device="mcu",
                 pins={"VDD": made["vdd"], "EN": made["en"], "TX": made["tx"], "GND": "GND", "SENSE": made["sense"]})
            call("add_part", name="U2", device="meter", pins={"VDD": "V33", "RX": made["rx"], "GND": "GND", "NC": made["nc"], "TX": made["reply"]})
            call("add_part", name="U3", device="supply", pins={"OUT": "V33", "GND": "GND"})
            call("add_part", name="R1", device="r", ohms=10000, tolerance=1, pins={"1": "V33", "2": "HELD"})
            call("add_part", name="R2", device="r", ohms=made["upper"], tolerance=1, pins={"1": "AC", "2": "S1"})
            call("add_part", name="R3", device="r", ohms=470000, tolerance=1, pins={"1": "S1", "2": "S2"})
            call("add_part", name="R4", device="r", ohms=470, tolerance=1, pins={"1": "S2", "2": "GND"})
            call("add_part", name="C1", device="c", pins={"1": "S2", "2": "GND"})
            call("add_part", name="R6", device="r", ohms=1000, tolerance=1, pins={"1": "SPARE", "2": "GND"})
            call("add_part", name="R5", device="r", ohms=1000, tolerance=1, pins={"1": "AC", "2": "GND"})
            call("set_level", net="GND", min_v=0, max_v=0, why="the reference")
            call("set_level", net="AC", min_v=-187, max_v=187, why="120 V and 10 %, at the peak")
            for tool, args in made["extra"]:
                call(tool, **args)
            try:
                said = call("check")
            except Refused as fault:
                said = str(fault)
            check(name, words in said, said)
            return call("voltages") if words.startswith("netlist") else None

    # It has no footprints, so the first thing that the board fails is that a pin has no pad.
    found = schematic("a schematic that passes", "netlist: U1.1 (VDD) has no pad")
    # The worst corner of the divider, worked out here: 187 V, with R4 1 % high, and R2 and R3 1 % low.
    worst = 187 * 474.7 / (474.7 + 2 * 465300)
    least, most = map(float, re.search(r"^S2: (\S+) to (\S+) V, proved from its resistors", found, re.M).groups())
    check("a net between resistors is proved, and is no more than 2 % wide", worst <= most <= 1.02 * worst and least == -most, found)
    check("a net that a part drives is taken as given", "TX: 0 to 3.4 V, taken as given (driven by U1.3 (TX))" in found, found)
    schematic("an input that nothing speaks to", "U2.2 (RX) has to be spoken to, and it is left open", rx=None, tx=None)
    schematic("an input that only a pull-up holds", "U2.2 (RX) has to be spoken to, and it is on HELD", rx="HELD", tx=None)
    schematic("and it needn't be spoken to if nobody reads its answer", "netlist: U1.1 (VDD) has no pad", rx="HELD", tx=None,
              reply=None, extra=[("connect", dict(part="R6", pin="1", net="GND"))])
    schematic("an input left open", "U1.2 (EN) is an input, left open, and nothing gives it a level", en=None,
              extra=[("connect", dict(part="R1", pin="2", net="SPARE")), ("connect", dict(part="R1", pin="1", net="SPARE"))])
    schematic("an input with only a capacitor", "U1.2 (EN) is an input, on HELD, and nothing gives it a level",
              extra=[("connect", dict(part="R1", pin="2", net="SPARE")), ("connect", dict(part="R1", pin="1", net="SPARE")),
                     ("add_part", dict(name="C2", device="c", pins={"1": "HELD", "2": "GND"}))])
    schematic("a supply pin that nothing feeds", "U1.1 (VDD) takes a supply, and it is on HELD, which nothing supplies", vdd="HELD")
    schematic("a supply pin left open", "U1.1 (VDD) takes a supply, and it is left open", vdd=None)
    schematic("a pin that isn't joined inside", "U2.4 (NC) isn't joined to anything", nc="GND")
    schematic("a pin alone on its net", "U1.3 (TX) is the only pin on TX", rx="HELD")
    schematic("two outputs on one net", "U1.3 (TX) and U3.1 (OUT) short each other or drive one net against each other, on V33", tx="V33", rx="V33")
    schematic("two supplies whose grounds meet", "netlist: U1.1 (VDD) has no pad",
              extra=[("add_part", dict(name="U4", device="supply", pins={"OUT": "SPARE", "GND": "GND"}))])
    schematic("a supply whose output is on its own return", "U3.1 (OUT) and U3.2 (GND) short each other",
              extra=[("connect", dict(part="U3", pin="OUT", net="GND"))])
    schematic("an output on ground", "U1.3 (TX) and U3.2 (GND) short each other", tx="GND", rx="HELD", reply=None,
              extra=[("connect", dict(part="R6", pin="1", net="GND"))])
    schematic("two supplies in series", "netlist: U1.1 (VDD) has no pad",
              extra=[("add_net", dict(name="V66", kind="low")), ("add_part", dict(name="U4", device="supply", pins={"OUT": "V66", "GND": "V33"})),
                     ("add_part", dict(name="C3", device="c", pins={"1": "V66", "2": "GND"}))])
    schematic("a coil on an open drain, whose kick nobody knows", "voltage: U5.2 (D) has limits, and nothing says",
              extra=[("define_device", dict(name="nmos", source="test", ground="3", pins=[
                         dict(number="1", name="G", role="input"), dict(number="2", name="D", role="pulls", max_v=30),
                         dict(number="3", name="S", role="passive")])), ("define_device", dict(name="coil", source="test", pins=two)),
                     ("add_net", dict(name="COIL", kind="low")),
                     ("add_part", dict(name="U5", device="nmos", pins={"1": "TX", "2": "COIL", "3": "GND"})),
                     ("add_part", dict(name="L1", device="coil", pins={"1": "COIL", "2": "V33"}))])
    schematic("a hot ground that stands on the live line", "voltage: HOTGND is hot, so it has to stay within 60 V of neutral",
              extra=[("add_net", dict(name="HOTGND", kind="hot")), ("add_net", dict(name="N", kind="neutral")),
                     ("set_level", dict(net="N", min_v=-187, max_v=187, why="the mains")),
                     ("set_level", dict(net="HOTGND", min_v=0, max_v=0, why="the reference, on the live line"))])
    schematic("a divider that lets too much through", "voltage: U1.5 (SENSE) can see -0.117281 V on S2, and it takes at least -0.1 V", upper=300000)
    schematic("a pin below its limit", "voltage: U1.2 (EN) can see -187 V on AC, and it takes at least -0.3 V", en="AC",
              extra=[("connect", dict(part="R1", pin="2", net="V33"))])
    schematic("a pin above its limit", "voltage: U1.2 (EN) can see 10 V on S1, and it takes at most", en="S1",
              extra=[("connect", dict(part="R1", pin="2", net="V33")), ("set_level", dict(net="S1", min_v=0, max_v=10, why="a test"))])
    strap = dict(name="strap", source="test", ground="4", supply="1", pins=[
        dict(number="1", name="VDD", role="power_in"), dict(number="2", name="SEL", role="pulled_input"),
        dict(number="3", name="MODE", role="input", min_v=-0.3, max_v=3.6), dict(number="4", name="GND", role="power_in")])
    schematic("an input with a pull inside the part, left open", "netlist: U1.1 (VDD) has no pad",
              extra=[("define_device", strap), ("add_part", dict(name="U5", device="strap", pins={"1": "V33", "2": None, "3": "V33", "4": "GND"}))])
    schematic("and another input on its net has a level", "netlist: U1.1 (VDD) has no pad",
              extra=[("define_device", strap), ("add_net", dict(name="STRAP", kind="low")),
                     ("add_part", dict(name="U5", device="strap", pins={"1": "V33", "2": "STRAP", "3": "STRAP", "4": "GND"}))])
    schematic("but an input beside it, with no pull, can't be left open", "U5.3 (MODE) is an input, left open",
              extra=[("define_device", strap), ("add_part", dict(name="U5", device="strap", pins={"1": "V33", "2": None, "3": None, "4": "GND"}))])
    schematic("a voltage that nobody knows", "voltage: U1.2 (EN) has limits, and nothing says",
              extra=[("add_part", dict(name="C2", device="c", pins={"1": "HELD", "2": "TX"}))])
    schematic("mains joined to the insulated side", "insulation: R9.1 is on FAR and R9.2 is on S1, with nothing insulating them",
              extra=[("add_part", dict(name="R9", device="r", ohms=1000000, tolerance=1, pins={"1": "FAR", "2": "S1"})),
                     ("add_part", dict(name="R8", device="r", ohms=1000000, tolerance=1, pins={"1": "FAR", "2": "FAR"}))])
    schematic("an optocoupler across the insulation", "netlist: U1.1 (VDD) has no pad",
              extra=[("add_part", dict(name="OC1", device="coupler", pins={"A": "FAR", "K": "FAR", "E": "GND", "C": None}))])

    # The log is the board: opening it again gives the same one, and a change by hand gets the same checks.
    path = folder / "c.jsonl"
    with opened(path) as server:
        whole = server.call("describe")
    with Server(binary, path) as server:
        check("a log opens as the same board", server.call("describe") == whole)
    lines = path.read_text().splitlines()
    for at, line in enumerate(lines):
        if json.loads(line)["tool"] == "add_plate":
            break
    entry = json.loads(lines[at])
    entry["args"]["x1"] = 60
    path.write_text("\n".join(lines[:at] + [json.dumps(entry)] + lines[at + 1:]) + "\n")
    try:
        Server(binary, path)
    except RuntimeError as fault:
        check("a log with mains moved by hand doesn't open", "status 1" in str(fault), fault)
    else:
        check("a log with mains moved by hand doesn't open", False)

    # Text that isn't a request.
    with Server(binary, folder / "d.jsonl") as server:
        for bad in ["{", "[]", '{"id": 1}', "[" * 100000, '"\\ud800"', '{"id":1,"method":"tools/call"}', "nul", "\x7f"]:
            server.process.stdin.write(bad + "\n")
            server.process.stdin.flush()
            if bad == "[]":
                continue
            answer = json.loads(server.process.stdout.readline())
            check(f"bad text {bad[:12]!r}", "error" in answer, answer)
        check("and the server still answers", server.ask("ping", {}) == {})

print(f"{passed} checks passed")
