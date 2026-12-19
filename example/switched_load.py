#!/usr/bin/env python3
"""Draws the example board through the MCP server, one call at a time, as an agent would.

It switches one 120 V, 15 A outlet with a relay. It is a test example for the tool, and not a product: nobody has
reviewed the circuit, and no board is to be ordered from it.

    python3 example/switched_load.py SERVER OUTPUT.jsonl
"""

import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent / "tests"))
from client import Server  # noqa: E402


def draw(call):
    call("new_board", name="switched-load", width=79.04, height=60)

    # The schematic.
    for name, kind in [
        ("LIVE_IN", "live"), ("LIVE_FUSED", "live"), ("LOAD", "live"), ("NEUTRAL", "neutral"), ("EARTH", "earth"),
        ("V5", "low"), ("GND", "low"), ("CTRL", "low"), ("GATE", "low"), ("COIL_LOW", "low"),
    ]:
        call("add_net", name=name, kind=kind)

    def through(pin, x, y, w, h, drill):
        return dict(pin=pin, x=x, y=y, w=w, h=h, drill=drill, round=w == h)

    def flat(pin, x, y, w, h):
        return dict(pin=pin, x=x, y=y, w=w, h=h)

    call("define_footprint", name="terminal-3x9.52", body=dict(x0=-4.76, y0=-5, x1=23.8, y1=5), pads=[
        through("1", 0, 0, 3, 4, 1.5), through("2", 9.52, 0, 3, 4, 1.5), through("3", 19.04, 0, 3, 4, 1.5)])
    call("define_footprint", name="fuse-5x20", body=dict(x0=-1.5, y0=-4.5, x1=24, y1=4.5), pads=[
        through("1", 0, 0, 3, 3, 1.3), through("2", 22.5, 0, 3, 3, 1.3)])
    # A common 16 A power relay with one contact. Each contact has two pins, 5.04 mm from the other contact's.
    call("define_footprint", name="relay-16A", body=dict(x0=-1.9, y0=-10.1, x1=27.1, y1=2.6), pads=[
        through("A1", 0, 0, 2.5, 2.5, 1.3), through("A2", 0, -7.5, 2.5, 2.5, 1.3),
        through("11", 20.3, 0, 2, 3, 1.3), through("11", 20.3, -7.5, 2, 3, 1.3),
        through("14", 25.34, 0, 2, 3, 1.3), through("14", 25.34, -7.5, 2, 3, 1.3)])
    call("define_footprint", name="header-3", body=dict(x0=-1.27, y0=-1.27, x1=1.27, y1=6.35), pads=[
        through("1", 0, 0, 1.7, 1.7, 1), through("2", 0, 2.54, 1.7, 1.7, 1), through("3", 0, 5.08, 1.7, 1.7, 1)])
    call("define_footprint", name="SOT-23", pads=[
        flat("1", -0.95, 1, 0.6, 1), flat("2", 0.95, 1, 0.6, 1), flat("3", 0, -1, 0.6, 1)])
    call("define_footprint", name="0805", pads=[flat("1", -0.95, 0, 1, 1.3), flat("2", 0.95, 0, 1, 1.3)])
    call("define_footprint", name="SOD-123", pads=[flat("1", 1.65, 0, 0.9, 1.2), flat("2", -1.65, 0, 0.9, 1.2)])

    # What each part's pins do. The limits are typical of such parts, and not read from one datasheet.
    def device(name, pins, **rest):
        call("define_device", name=name, source="example: a typical part, not one datasheet", **rest, pins=[
            dict(zip(("number", "name", "role", "side", "min_v", "max_v"), pin)) if len(pin) != 5
            else dict(zip(("number", "name", "role", "min_v", "max_v"), pin)) for pin in pins])

    # 120 V and 10 % more is 187 V at the peak.
    device("mains-terminal", [("1", "L", "power_out", -187, 187), ("2", "N", "power_return"), ("3", "PE", "power_return")],
           ground="N")
    device("outlet-terminal", [("1", "PE", "passive"), ("2", "N", "passive"), ("3", "L", "passive")])
    device("fuse", [("1", "A", "passive"), ("2", "B", "passive")])
    device("relay", [("A1", "A1", "passive", "coil"), ("A2", "A2", "passive", "coil"),
                     ("11", "COM", "passive", "contact"), ("14", "NO", "passive", "contact")],
           sides=[dict(name="coil"), dict(name="contact")])
    device("control-header", [("1", "V5", "power_out", 4.75, 5.25), ("2", "CTRL", "output"), ("3", "GND", "power_return")],
           ground="GND", supply="V5")
    device("n-mosfet", [("1", "G", "input", -20, 20), ("2", "S", "passive"), ("3", "D", "pulls", -0.3, 30)], ground="S")
    device("resistor", [("1", "1", "passive"), ("2", "2", "passive")])
    device("diode", [("1", "K", "passive"), ("2", "A", "passive")])

    call("add_part", name="J1", device="mains-terminal", footprint="terminal-3x9.52", value="mains in",
         pins={"L": "LIVE_IN", "N": "NEUTRAL", "PE": "EARTH"})
    call("add_part", name="J2", device="outlet-terminal", footprint="terminal-3x9.52", value="outlet",
         pins={"PE": "EARTH", "N": "NEUTRAL", "L": "LOAD"})
    call("add_part", name="F1", device="fuse", footprint="fuse-5x20", value="15 A",
         pins={"1": "LIVE_IN", "2": "LIVE_FUSED"})
    call("add_part", name="K1", device="relay", footprint="relay-16A", value="5 V coil, 16 A contact",
         pins={"A1": "V5", "A2": "COIL_LOW", "COM": "LIVE_FUSED", "NO": "LOAD"})
    call("add_part", name="J3", device="control-header", footprint="header-3", value="control",
         pins={"V5": "V5", "CTRL": "CTRL", "GND": "GND"})
    call("add_part", name="Q1", device="n-mosfet", footprint="SOT-23", value="N-channel, 30 V",
         pins={"G": "GATE", "S": "GND", "D": "COIL_LOW"})
    call("add_part", name="D1", device="diode", footprint="SOD-123", value="flyback diode",
         pins={"K": "V5", "A": "COIL_LOW"})
    call("add_part", name="R1", device="resistor", footprint="0805", value="100 ohm", ohms=100, tolerance=5,
         pins={"1": "CTRL", "2": "GATE"})
    call("add_part", name="R2", device="resistor", footprint="0805", value="100 kohm", ohms=100000, tolerance=5,
         pins={"1": "GATE", "2": "GND"})

    call("set_level", net="NEUTRAL", min_v=0, max_v=0, why="the reference of the mains side")
    call("set_level", net="GND", min_v=0, max_v=0, why="the reference of the low-voltage side")
    call("set_level", net="COIL_LOW", min_v=0, max_v=6.5, why="D1 holds the coil's kick to V5 and its own drop")

    # The fuse, and the contact that it feeds. The tool works out from the parts where a current can go.
    call("add_path", part="F1", a="1", b="2", fuse_amps=15)
    call("add_path", part="K1", a="11", b="14")

    # The layout. Mains runs along the top, and low voltage along the bottom.
    call("place_part", part="J1", x=10, y=8)
    call("place_part", part="J2", x=50, y=8)
    call("place_part", part="F1", x=10, y=33)
    call("place_part", part="K1", x=55, y=51.94, turn=90)
    call("place_part", part="J3", x=12, y=48.45)
    call("place_part", part="R1", x=28, y=50.99)
    call("place_part", part="R2", x=32, y=51.94, turn=270)
    call("place_part", part="Q1", x=38, y=51.94, turn=270)
    call("place_part", part="D1", x=51.25, y=51.94)

    call("add_plate", net="EARTH", x0=27, y0=5, x1=52.5, y1=11)
    call("add_plate", net="NEUTRAL", x0=17.02, y0=5, x1=22.02, y1=20)
    call("add_plate", net="NEUTRAL", x0=17.02, y0=15, x1=62.02, y1=20)
    call("add_plate", net="NEUTRAL", x0=57.02, y0=5, x1=62.02, y1=20)
    call("add_plate", net="LIVE_IN", x0=7.5, y0=5, x1=12.5, y1=35.5)
    call("add_plate", net="LIVE_FUSED", x0=30, y0=30.64, x1=57, y1=35.5)
    call("add_plate", net="LOAD", x0=45.5, y0=23, x1=71.54, y1=27.6)
    call("add_plate", net="LOAD", x0=66.54, y0=5, x1=71.54, y1=27.6)

    def track(net, x0, y0, x1, y1):
        call("add_track", net=net, x0=x0, y0=y0, x1=x1, y1=y1, width=0.5)

    track("V5", 12, 48.45, 55, 48.45)
    track("V5", 55, 48.45, 55, 51.94)
    track("V5", 52.9, 51.94, 55, 51.94)
    track("CTRL", 12, 50.99, 27.05, 50.99)
    track("GATE", 28.95, 50.99, 37, 50.99)
    track("GND", 12, 53.53, 32, 53.53)
    track("GND", 32, 52.89, 37, 52.89)
    track("COIL_LOW", 39, 51.94, 49.6, 51.94)


def main():
    binary, log = sys.argv[1:]
    pathlib.Path(log).unlink(missing_ok=True)
    with Server(binary, log) as server:
        def call(tool, /, **args):
            print(f"{tool}: {server.call(tool, **args)}")
        draw(call)
        call("check")
        call("view")
        call("release")


if __name__ == "__main__":
    main()
