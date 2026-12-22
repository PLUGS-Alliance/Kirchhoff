"""The second round: a robot attempts the whole build of revision A or B in MuJoCo, and then takes the unit apart again.
It writes what happened at each step and judges nothing: the Rattle crate cell/ reads that and judges it.

It stands on cell/run.py, which holds the arm, the lid, the gasket, the screws and the nest. What this file adds:
- by contact: the board against the walls, the bosses, the pins and the panel connectors; the plugs in their headers; the
  wires, as chains of links that bend, against the lid, its pillars and pedestals, the parts and the walls; the robot's
  touches on the rim.
- by formula: the gap pads (they push back when squeezed, and stick), the cups on the transformers, the plugs' contacts
  (a set force to push in and to pull out), and a screw's way out of its thread.
- declared: the change of tool; that a closed gripper holds its plug and centres it between its fingers; that a bit within
  0.4 mm of a screw's socket drops into it.
- not here: a camera, the harness shop's bench, tightening a terminal's screw, and the arm's links touching things, which
  cell/clash.py looks at afterwards.

  build.py REV place OUT ARM                              where the arm stands, and whether it follows every leg
  build.py REV run OUT ARM[,ARM] blind[,touch] MM[,MM] N [JOBS]     the build and then the teardown
  build.py REV canary OUT                                 faults that must be seen
"""
import json, math, os, pickle, sys, time
from multiprocessing import Pool
from xml.etree import ElementTree

HERE = {"A": "results/micro-inverter/product", "B": "results/micro-inverter-b/product"}
REV = os.environ.get("CELL_REV") or (sys.argv[1] if len(sys.argv) > 1 and sys.argv[1] in HERE else "B")
os.environ["CELL_SOLIDS"] = HERE[REV] + "/cell-solids.json"
import numpy as np
import mujoco
import run
from run import MM, DT, NEST, STAND, TRAY, MIDDLE, LONG, WIDE, RIM, LID_IN, LID_TOP, CLEAR, SCREW, SOLIDS, ORDER, HOLES, box, nums, ring, touch, turned, rotz, write

FACTS = run.load("worlds/build.json")


def fact(group, name):
    if group == "layout" and name in run.BENCH:
        return run.BENCH[name]
    row = FACTS[group][name]
    return row["value"] if "value" in row else row["values"]


run.NOSE = fact("layout", "nose")
TICK = run.ROUNDS * DT
# More kinds of touch, beside those of run.py: 64 the board and the box, 128 its holes and the pins, 256 plugs and headers,
# 512 wires, 1024 the lid's pillars, 2048 the probe and the rim
PARTS = {p["part"]: p for p in SOLIDS["parts"]}
AT, SIZE = np.array(SOLIDS["board"]["at"]) * MM, np.array(SOLIDS["board"]["size"]) * MM
MID = np.array([AT[0] + SIZE[0] / 2, AT[1] + SIZE[1] / 2, AT[2]])          # the board's own origin, in the shop's frame
BOARD_AT = np.array([run.BENCH.get("board_x", NEST[0] + LONG / 2), fact("layout", "board_tray")[0], fact("layout", "board_tray")[1]])
SITES = [np.array(h) * MM for h in SOLIDS["board_screws"]]
WALL = SOLIDS["wall"] * MM
IN = [[SOLIDS["base"]["prisms"][1][k][0] * MM, SOLIDS["base"]["prisms"][1][k][1] * MM] for k in ("x", "y")]
ENDS = {e["what"]: np.array(e["at"]) * MM for e in SOLIDS["ends"]}
PARKS = {p["for"]: np.array([*p["at"], p["up"]]) * MM for p in SOLIDS.get("parks", [])}
HEADERS = ("J1", "J2") if PARKS else ()
OUTWARD = {"J1": -1.0, "J2": 1.0}                    # the side that a plug's wires leave by, along x


def centre(name):
    p = PARTS[name]
    return np.array([(p["x"][0] + p["x"][1]) / 2, (p["y"][0] + p["y"][1]) / 2, p["z"][1]]) * MM


CUP_AT = np.array([centre(n) for n in fact("board", "cup_on")])
GRIP = CUP_AT.mean(0)                                # where the board's vacuum head goes, in the shop's frame


def header(name):
    """A header's row of pins in the shop's frame, its half length along the row, and the plug's extents along x from it."""
    p = PARTS[name]
    out = OUTWARD[name]
    x = p["x"][1] * MM - 0.0048 if out < 0 else p["x"][0] * MM + 0.0048      # the body reaches 4.8 mm to the wires' far side
    return np.array([x, (p["y"][0] + p["y"][1]) / 2 * MM, AT[2] + SIZE[2]]), (p["y"][1] - p["y"][0]) / 2 * MM


def masses():
    """The board with its parts as one solid: each part's share of the weight goes by its volume."""
    bare, all_ = fact("board", "bare"), fact("board", "mass")
    rows = [(bare, MID + [0, 0, 0.0005], np.array([SIZE[0], SIZE[1], 0.001]))]
    vol = {n: np.prod([(p[k][1] - p[k][0]) for k in "xyz"]) for n, p in PARTS.items()}
    for n, p in PARTS.items():
        rows.append(((all_ - bare) * vol[n] / sum(vol.values()), np.array([(p[k][0] + p[k][1]) / 2 for k in "xyz"]) * MM,
                     np.array([p[k][1] - p[k][0] for k in "xyz"]) * MM))
    com = sum(m * c for m, c, _ in rows) / all_
    I = np.zeros((3, 3))
    for m, c, s in rows:
        r = c - com
        I += m * (np.dot(r, r) * np.eye(3) - np.outer(r, r)) + m / 12 * np.diag([s[1] ** 2 + s[2] ** 2, s[0] ** 2 + s[2] ** 2, s[0] ** 2 + s[1] ** 2])
    return com - MID, np.diag(I)


# ---------------------------------------------------------------- the wires

def curve(points, n):
    """n + 1 points spaced evenly along a smooth line through the given ones."""
    p = np.array(points, float)
    q = [p[0]]
    ext = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    for k in range(len(p) - 1):
        a, b, c, d = ext[k:k + 4]
        for t in np.linspace(0, 1, 40)[1:]:
            q.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t ** 2 + (3 * b - a - 3 * c + d) * t ** 3))
    q = np.array(q)
    s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))])
    return np.array([[np.interp(u, s, q[:, k]) for k in range(3)] for u in np.linspace(0, s[-1], n + 1)]), s[-1]


def frames(line):
    """A frame for each link, its x axis along the link, each turned from the last by the least."""
    out, R = [], None
    for a, b in zip(line, line[1:]):
        x = (b - a) / np.linalg.norm(b - a)
        side = np.array([0, 0, 1.0]) if R is None else R[:, 2]
        z = side - x * np.dot(side, x)
        z /= np.linalg.norm(z)
        R = np.column_stack([x, np.cross(z, x), z])
        out.append(R)
    return out


def quat(R):
    q = np.zeros(4)
    mujoco.mju_mat2Quat(q, np.asarray(R, float).flatten())
    return q


def wire(name, points, r, tint, last=""):
    """A wire fixed to the box at its first point, as links with a ball joint before each. `last` rides on its last link."""
    n = fact("wire", "pieces")
    line, long = curve(points, n)
    R = frames(line)
    step = long / n
    k = (float(os.environ.get("CELL_BEND", 0)) or fact("wire", "bend")) / step
    m = max(fact("wire", "mass") * step, 2e-4)
    text, tail = "", ""
    for i in range(n):
        pos = line[0] if i == 0 else [np.linalg.norm(line[i] - line[i - 1]), 0, 0]
        turn = R[0] if i == 0 else R[i - 1].T @ R[i]
        far = np.linalg.norm(line[i + 1] - line[i])
        joint = "" if i == 0 else f'<joint name="{name}_{i}" type="ball" stiffness="{k:.6g}" damping="0.002" armature="3e-6"/>'
        text += (f'<body name="{name}{i}" pos="{nums(pos)}" quat="{nums(quat(turn))}" gravcomp="0">{joint}'
                 f'<inertial pos="{far / 2:.6g} 0 0" mass="{m:.3g}" diaginertia="1e-8 2e-8 2e-8"/>'
                 f'<geom name="{name}g{i}" type="capsule" fromto="0 0 0 {far:.6g} 0 0" size="{r}" contype="512" conaffinity="0" rgba="{tint}" mass="0"/>')
        tail += "</body>"
    end = R[-1].T
    if last:
        text += last(line[-1], end, np.linalg.norm(line[-1] - line[-2]))
    return text + tail, long


def plug_shape(name):
    """The plug about the middle of its row, z from the foot of its nose, x as in the shop's frame."""
    _, half = header(name)
    out = OUTWARD[name]
    wall, floor, tall = fact("plug", "shroud")
    room, across, along = fact("plug", "nose")
    x0, x1 = sorted((out * (3.8e-3 - wall - room), -out * (4.8e-3 - wall - room)))
    y = half - wall - room
    deep = tall - floor
    ring_ = lambda dx, z: [(x, yy, z) for x in (x0 + dx, x1 - dx) for yy in (-y + dx, y - dx)]
    nose = ring_(across, 0) + ring_(0, along) + ring_(0, deep)
    a, b = sorted((out * 3.8e-3, -out * 5.5e-3))
    return nose, (a, b, half - 0.0006, deep, deep + fact("plug", "tall")), deep


def plug_body(name):
    """The plug as a child of its first wire's last link."""
    nose, (a, b, y, z0, z1), deep = plug_shape(name)
    entry = 0.014

    def last(end, back, far):
        # end: where the wire reaches the plug, in the shop's frame; back: turns the shop's axes into the link's
        row = PARKS[name][:2]
        origin = np.array([row[0], row[1], PARKS[name][2]])
        pos = back @ (origin - end) + [far, 0, 0]
        m = fact("plug", "mass")
        return (f'<body name="plug{name}" pos="{nums(pos)}" quat="{nums(quat(back))}"><inertial pos="0 0 0.012" mass="{m}" diaginertia="6e-6 6e-6 6e-6"/>'
                f'<geom name="nose{name}" type="mesh" mesh="nose{name}" contype="256" conaffinity="0" material="plug" mass="0"/>'
                + box(f"plugbox{name}", [a, b], [-y, y], [z0, z1], 'contype="256" conaffinity="1028" material="plug" mass="0"')
                + f'<site name="plug{name}" pos="0 0 {z1}" size="0.001"/></body>')
    return last, entry


def wires():
    """Every wire in revision B, from the wall to its parked plug, and what ties the second wire of each pair to the plug."""
    base, ties, lengths = [], [], {}
    r = {"J1": 0.00155, "J2": 0.00165}
    for name, pair in (("J1", ("PV+ in", "PV- in")), ("J2", ("cord", "cord"))):
        (row, half), park, out = header(name), PARKS[name], OUTWARD[name]
        pitch = 0.00254 if name == "J1" else 0.00381
        face = park[0] + out * 3.8e-3
        z = park[2] + 0.014
        for k, end in enumerate(pair):
            s = 1.0 if k == 0 else -1.0
            at = ENDS[end]
            y = park[1] + s * pitch
            if name == "J1":
                far = at[1] - y                      # the connector stands to one side: a loop out to the wall and back
                pts = [at, at + [0.007, 0, 0], at + [0.009, -0.25 * far, 0.001], [at[0] - 0.012, y + 0.42 * far, z], [at[0] - 0.013, y + 0.12 * far, z], [face - 0.009, y, z], [face, y, z]]
                tint = "0.75 0.15 0.18 1" if k == 0 else "0.12 0.12 0.12 1"
            else:
                a = at + [-0.003, 0.003 * s, 0.004 * k]
                pts = [a, a + [-0.008, 0.002, 0], a + [-0.009 - 0.002 * k, 0.018, 0.001], [IN[0][1] - 0.004, y - 0.016, z], [IN[0][1] - 0.0045, y - 0.006, z], [face + 0.006, y, z], [face, y, z]]
                tint = "0.12 0.12 0.12 1" if k == 0 else "0.93 0.93 0.93 1"
            last = plug_body(name)[0] if k == 0 else ""
            text, long = wire(f"w{name}{k}_", pts, r[name], tint, last)
            base.append(text)
            lengths[f"{name}{'+-'[k]}"] = round(long / MM, 1)
        ties.append(f'<weld name="tie{name}" body1="w{name}1_{fact("wire", "pieces") - 1}" body2="plug{name}" solref="0.004 1"/>')
    return base, ties, lengths


# ---------------------------------------------------------------- the scene

def tools():
    """The board's vacuum head and the gripper, on the same flange as the lid's head and the screwdriver."""
    seen = run.SEEN
    z = run.NOSE
    cups = "".join(f'<geom type="cylinder" fromto="{nums([c[0] - GRIP[0], -(c[1] - GRIP[1]), z - 0.025])} {nums([c[0] - GRIP[0], -(c[1] - GRIP[1]), z])}" size="{r + 0.0025}" {seen} material="rubber" mass="0"/>' for c, r in zip(CUP_AT, fact("board", "cup_r")))
    half = np.abs(CUP_AT - GRIP).max(0)
    thick, wide, reach, long = fact("plug", "finger")
    y = 0.0076
    fingers = "".join(box(f"finger{s}", [-wide / 2, wide / 2], sorted((s * y, s * (y + thick))), [-long + reach, reach], f'{seen} material="tool" mass="0"') for s in (-1, 1))
    return (f'<body name="cup2" gravcomp="1"><inertial pos="0 0 0.05" mass="0.5" diaginertia="0.001 0.001 0.001"/>'
            f'<geom name="cup2_post" type="cylinder" fromto="0 0 0 0 0 {z - 0.03}" size="0.016" {seen} material="tool" mass="0"/>'
            f'<geom name="cup2_bar" type="box" pos="0 0 {z - 0.028}" size="{half[0] + 0.008} {half[1] + 0.008} 0.004" {seen} material="tool" mass="0"/>{cups}<site name="cup2" pos="0 0 {z}" size="0.001"/></body>'), fingers


def more():
    """What the second round adds to run.py's scene."""
    m = {"base": [], "lid": [], "world": [], "asset": [], "equality": []}
    com, inertia = masses()
    # the box, as the board and the wires meet it
    (x0, x1), (y0, y1) = IN
    stop = 'contype="0" conaffinity="576" group="3"'
    for x, y in (([x0 - WALL, x0], [y0 - WALL, y1 + WALL]), ([x1, x1 + WALL], [y0 - WALL, y1 + WALL]), ([x0, x1], [y0 - WALL, y0]), ([x0, x1], [y1, y1 + WALL])):
        m["base"].append(box(None, x, y, [0, RIM], stop))
    m["base"].append(box(None, [x0, x1], [y0, y1], [0, 0.003], 'contype="0" conaffinity="512" group="3"'))
    for p in SOLIDS["base"]["prisms"]:
        if p["what"] == "a block":
            m["base"].append(box(None, *[[a * MM for a in p[k]] for k in "xyz"], f'{run.SEEN} material="pad"'))
    edge = 0.003
    for x, y in (([0, LONG], [0, edge]), ([0, edge], [edge, WIDE])):       # the rim's edge, for the probe
        m["base"].append(box(None, x, y, [0.045, LID_IN], 'contype="0" conaffinity="2048" group="3"'))
    for h in SITES:
        m["base"].append(f'<geom type="cylinder" fromto="{h[0]} {h[1]} 0.003 {h[0]} {h[1]} {AT[2]}" size="0.0035" contype="0" conaffinity="64" material="base"/>')
    # the board
    B = [box("board_plate", [-SIZE[0] / 2, SIZE[0] / 2], [-SIZE[1] / 2, SIZE[1] / 2], [0, SIZE[2]], 'contype="64" conaffinity="1792" material="board" mass="0"')]
    for n, p in PARTS.items():
        if p["z"][1] - p["z"][0] > 1.0 and n not in HEADERS:
            x, y, z = [[a * MM - MID[i] for a in p[k]] for i, k in enumerate("xyz")]
            tint = "part" if n not in ("T1", "T2", "L3", "L4") else "core"
            B.append(box("part_" + n, x, y, z, f'contype="64" conaffinity="1796" material="{tint}" mass="0"'))
    r = fact("board", "hole_r")
    for h in SITES:
        c = h - MID[:2]
        B.append(ring(c, r, 0.0068, [0, SIZE[2]], f'contype="{128 if PARKS else 0}" conaffinity="{0 if PARKS else 2}" group="3" mass="0"'))
        if not PARKS:
            for ux, uy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                hx, hy = (0.0004, 0.0007) if ux else (0.0007, 0.0004)
                B.append(f'<geom type="box" pos="{nums([c[0] + 0.0024 * ux, c[1] + 0.0024 * uy, SIZE[2] / 2])}" size="{hx} {hy} {SIZE[2] / 2}" {touch(32, False)} group="3" mass="0"/>')
    if PARKS:                                       # revision B: pins, pillars, headers, plugs, wires
        shank, up, cone, tip = fact("board", "pin")
        prof = [(shank, -0.0005), (shank, SIZE[2] + up), (tip, SIZE[2] + up + cone)]
        m["asset"].append(f'<mesh name="boardpin" vertex="{turned(prof, 16)}"/>')
        wall, floor, tall = fact("plug", "shroud")
        for h in SITES:
            m["base"].append(f'<geom type="mesh" mesh="boardpin" pos="{h[0]} {h[1]} {AT[2]}" contype="0" conaffinity="1152" material="nylon"/>')
            c = h - MIDDLE[:2]
            m["lid"].append(ring(c, 0.0019, 0.003, [AT[2] + SIZE[2] - LID_TOP, LID_IN - LID_TOP], 'contype="1024" conaffinity="512" material="nylon" mass="0"', 8))
        slides = []
        for name in HEADERS:
            row, half = header(name)
            row = row - MID
            out = OUTWARD[name]
            a, b = sorted((row[0] + out * 3.8e-3, row[0] - out * 4.8e-3))
            skin = 'contype="0" conaffinity="256" material="header" mass="0"'
            z = [row[2], row[2] + tall]
            B.append(box(f"head{name}", [a, b], [row[1] - half, row[1] + half], [z[0], z[0] + floor], skin))
            for x, y in (([a, a + wall], [row[1] - half, row[1] + half]), ([b - wall, b], [row[1] - half, row[1] + half]),
                         ([a + wall, b - wall], [row[1] - half, row[1] - half + wall]), ([a + wall, b - wall], [row[1] + half - wall, row[1] + half])):
                B.append(box(None, x, y, z, skin))
            # the contacts' grip, in the solver itself: a line from far under the header to the plug, held fast or let slide
            B.append(f'<site name="under{name}" pos="{row[0]} {row[1]} {row[2] + floor - 0.08}" size="0.0005" rgba="0 0 0 0"/>')
            slides.append(f'<spatial name="grip{name}" width="0.0001" rgba="0 0 0 0" limited="true" range="0 3" solreflimit="0.002 1" solimplimit="0.99 0.9999 0.00001" solreffriction="0.002 1" solimpfriction="0.99 0.9999 0.00001"><site site="under{name}"/><site site="plug{name}"/></spatial>')
            nose = plug_shape(name)[0]
            m["asset"].append(f'<mesh name="nose{name}" vertex="{" ".join(nums(v) for v in nose)}"/>')
            p = PARKS[name]
            m["base"].append(f'<geom type="cylinder" fromto="{p[0]} {p[1]} 0.003 {p[0]} {p[1]} {p[2] - 0.0005}" size="0.0035" {run.SEEN} material="nylon"/>')
            m["equality"] += [f'<weld name="park{name}" body1="plug{name}" body2="base" solref="0.004 1"/>', f'<weld name="take{name}" body1="plug{name}" body2="nose" active="false" solref="0.004 1"/>']
        m["tendon"] = "<tendon>" + "".join(slides) + "</tendon>"
        w, ties, _ = wires()
        m["base"] += w
        m["equality"] += ties
        for n in ("PV+ in", "PV- in"):
            c = ENDS[n]
            m["base"].append(f'<geom type="cylinder" fromto="{x0 - 0.031} {c[1]} {c[2]} {c[0]} {c[1]} {c[2]}" size="0.0075" contype="0" conaffinity="64" material="rubber"/>')
        c = ENDS["cord"]
        m["base"].append(f'<geom type="cylinder" fromto="{x1 - 0.003} {c[1]} {c[2]} {x1 + 0.027} {c[1]} {c[2]}" size="0.012" {run.SEEN} material="arm"/>')
    else:                                           # revision A: panel connectors over the board, tapped bosses, six nylon screws
        for n in ("PV+ in", "PV- in"):
            c = ENDS[n]
            m["base"].append(f'<geom type="cylinder" fromto="{c[0]} {y1 + 0.031} {c[2]} {c[0]} {c[1]} {c[2]}" size="0.006" contype="0" conaffinity="64" material="rubber"/>')
            m["base"].append(f'<geom type="cylinder" fromto="{c[0]} {y1} {c[2]} {c[0]} {y1 - 0.005} {c[2]}" size="0.01" contype="0" conaffinity="64" material="rubber"/>')
        s = BOARD_SCREWS.size
        prof = [(s["tip_r"], -s["long"]), (s["shank_r"], -s["long"] + s["tip_h"]), (s["shank_r"], 0)]
        m["asset"].append(f'<mesh name="nylon" vertex="{turned(prof)}"/>')
        for i, h in enumerate(SITES):
            m["base"].append(ring(h, s["nut_mouth_r"], 0.0034, [AT[2] - 0.001, AT[2] + 1e-5], touch(2, False) + ' group="3"'))
            m["world"].append(f'<body name="nyl{i}" pos="{nums(BOARD_SCREWS.at(i))}" gravcomp="1"><freejoint name="nyls{i}"/>'
                              f'<inertial pos="0 0 -0.001" mass="0.1" diaginertia="2e-5 2e-5 1e-5"/>'
                              f'<geom name="nylshank{i}" type="mesh" mesh="nylon" {touch(2, True)} material="nylon"/>'
                              f'<geom name="nylhead{i}" type="cylinder" fromto="0 0 0 0 0 {s["head_h"]}" size="{s["head_r"]}" {touch(32, True)} material="nylon"/></body>')
            m["equality"] += [f'<weld name="nylhold{i}" body1="nyl{i}" body2="world"/>', f'<weld name="nylgrip{i}" body1="nyl{i}" body2="nose" active="false"/>']
        m["base"].append(f'<site name="tether0" pos="{nums(ENDS["earth"])}" size="0.001"/>')
        m["lid"].append(f'<site name="tether1" pos="{nums([ENDS["earth"][0] - LONG / 2, ENDS["earth"][1] - WIDE / 2, -run.PLATE])}" size="0.001"/>')
        m["tendon"] = '<tendon><spatial name="bond" limited="true" range="0 3" width="0.0012" rgba="0.2 0.6 0.25 1"><site site="tether0"/><site site="tether1"/></spatial></tendon>'
    m["lid"].append(box(None, [-LONG / 2 + 0.014, LONG / 2 - 0.014], [-WIDE / 2 + 0.014, WIDE / 2 - 0.014], [-run.PLATE, -run.PLATE + 0.001], 'contype="0" conaffinity="512" group="3" mass="0"'))
    m["world"].append(f'<body name="board" pos="{nums(BOARD_AT)}"><freejoint name="board"/><inertial pos="{nums(com)}" mass="{fact("board", "mass")}" diaginertia="{nums(inertia)}"/>{chr(10).join(B)}</body>')
    m["world"].append(f'<geom type="box" pos="{nums(BOARD_AT - [0, 0, 0.012])}" size="{SIZE[0] / 2 - 0.02} {SIZE[1] / 2 - 0.02} 0.008" {run.SEEN} material="post"/>')
    m["equality"].append('<weld name="btray" body1="board" body2="world"/>')
    m["asset"].append('<material name="pad" rgba="0.84 0.5 0.54 1"/><material name="nylon" rgba="0.96 0.95 0.9 1"/><material name="plug" rgba="0.2 0.62 0.36 1"/><material name="header" rgba="0.13 0.4 0.24 1"/><material name="core" rgba="0.33 0.33 0.36 1"/>')
    return m


BOARD_SCREWS = None
if not PARKS:
    BOARD_SCREWS = run.Fastener("nyl", [(*h, 0.0016) for h in SITES], [(*h, 0.0) for h in SITES],
                                {"shank_r": 0.00148, "tip_r": 0.0011, "tip_h": 0.0004, "long": 0.0045, "head_r": 0.003, "head_h": 0.0024, "pitch": 0.0005,
                                 "nut_top": float(AT[2]), "nut_mouth_r": 0.00165, "start_tilt": 3.0, "first_turn": 0.25},
                                np.array(run.BENCH.get("board_stand", [0.18, -0.24, 0.02])), float(AT[2] + SIZE[2]), 6.0, 0.15, 0.3, 0.003, 5.0)


# the figures that the forces use at every step
PAD_THICK, PAD_STIFF, PAD_SHEAR, PAD_LOSS, BOARD_MASS = fact("pad", "thick"), fact("pad", "stiff"), fact("pad", "shear"), fact("pad", "loss"), fact("board", "mass")
CUP_K, CUP_C, CUP_HOLD = np.array([5000.0, 5000.0, 10000.0]) / 4, np.array([5.0, 5.0, 10.0]), np.array(fact("board", "cup_hold"))
SEAT = {n: header(n)[0] - MID + [0, 0, fact("plug", "shroud")[1]] for n in HEADERS}
DEEP = {n: plug_shape(n)[2] for n in HEADERS}
FOAM_DAMP = fact("pad", "foam_damp")
NEAR = {"lid": 2e-6, "feet": 5e-7, "pads": 1e-7}      # m: the gasket gives about 40 N/mm, the lid's pads 900, the board's 4,700
BITE, PLUG_PUSH, PLUG_PULL = (fact("plug", k) for k in ("bite", "push", "pull"))
FOOT = fact("plug", "foot")


def model(arm, foot, shift, turn, fault=None, yaw=0.0):
    text, fingers = tools()
    run.TOOLS = text
    xml = run.scene(arm, foot, "nest", shift, turn, fault, yaw, more())
    xml = xml.replace('<site name="nose" pos="0 0 0" size="0.001"/>', f'{fingers}<geom name="probe" type="sphere" size="0.002" contype="2048" conaffinity="0" group="3" mass="0"/><site name="nose" pos="0 0 0" size="0.001"/>')
    m = mujoco.MjModel.from_xml_string(sorted_by_touch(xml))
    m.opt.enableflags |= int(mujoco.mjtEnableBit.mjENBL_SLEEP)      # a body that lies still and that nothing pushes is left out
    return m


def sorted_by_touch(xml):
    """The same scene, with the shapes of the lid, the base and the board put into fixed child bodies by what they can touch.
    MuJoCo rules out a pair of bodies whole before it looks at their shapes, so this saves time and changes no contact."""
    root = ElementTree.fromstring(xml)
    for body in list(root.iter("body")):
        if body.get("name") not in ("lid", "base", "board"):
            continue
        kinds = {}
        for g in [g for g in body if g.tag == "geom" and g.get("contype") is not None]:
            kinds.setdefault((g.get("contype"), g.get("conaffinity")), []).append(g)
        for k, (kind, geoms) in enumerate(sorted(kinds.items())):
            child = ElementTree.SubElement(body, "body", {"name": f"{body.get('name')}_kind{k}"})
            ElementTree.SubElement(child, "inertial", {"pos": "0 0 0", "mass": "1e-9", "diaginertia": "1e-12 1e-12 1e-12"})
            for g in geoms:
                body.remove(g)
                child.append(g)
    return ElementTree.tostring(root, encoding="unicode")


# ---------------------------------------------------------------- the trial

def pad_patches(cell=0.012):
    """The pads under the board as patches: the middle of each, from the board's middle, and its area. The blocks' pieces
    are cut on a half millimetre and put together in squares of 12 mm. Until 22 December 2026 this took the block's box,
    264 cm2, for its area, which is 85 cm2."""
    fine = 0.5
    pieces = np.array(SOLIDS["block_pieces"])
    x0, y0 = pieces[:, 0].min(), pieces[:, 2].min()
    wide, high = int(round((pieces[:, 1].max() - x0) / fine)), int(round((pieces[:, 3].max() - y0) / fine))
    on = np.zeros((wide, high), bool)
    for a, b, c, d in pieces:
        on[int(round((a - x0) / fine)):int(round((b - x0) / fine)), int(round((c - y0) / fine)):int(round((d - y0) / fine))] = True
    i, j = np.nonzero(on)
    x, y = (x0 + (i + 0.5) * fine) * MM, (y0 + (j + 0.5) * fine) * MM
    box = np.stack([(x - x.min()) // cell, (y - y.min()) // cell]).astype(int)
    _, which = np.unique(box, axis=1, return_inverse=True)
    which = which.ravel()
    n = np.bincount(which)
    middle = np.column_stack([np.bincount(which, x) / n, np.bincount(which, y) / n, np.full(len(n), AT[2])]) - MID
    return middle, n * (fine * MM) ** 2


class Springs:
    """Stiff springs between the board, the lid and the box, worked out for the end of the step, so that they cannot run away.

    A pad's spring moves half a kilogram 500 times a second, and an edge of the board faster still, so a force worked out
    at the start of a step overshoots. Here the speeds at the end of the step are solved for first, for each body as a whole
    (its slide and its turn), with everything else that pushes on it taken as it was a step ago. At rest that gives the
    spring's own force exactly. A form that left the other pushes out was ten times too soft at rest, and one that took
    each patch by itself let the board buzz and walk."""

    def __init__(self, trial, bodies):
        self.t, self.ids = trial, bodies
        self.was, self.gave, self.when = None, np.zeros(6 * len(bodies)), -1.0

    def solve(self, sets):
        """Each set: (body, arms, body or None, arms, displacement, stiffness, damping), arms from the mass centres, all in
        the world's axes. Gives the force on the first body at each patch, and the way to say what was really used."""
        d, m, n = self.t.d, self.t.m, len(self.ids)
        M, now = np.zeros((6 * n, 6 * n)), np.zeros(6 * n)
        for k, b in enumerate(self.ids):
            mujoco.mj_objectVelocity(m, d, mujoco.mjtObj.mjOBJ_BODY, b, self.t.v6, 0)
            now[6 * k:6 * k + 3], now[6 * k + 3:6 * k + 6] = self.t.v6[3:], self.t.v6[:3]
            R = d.ximat[b].reshape(3, 3)
            M[6 * k:6 * k + 3, 6 * k:6 * k + 3] = np.eye(3) * m.body_mass[b]
            M[6 * k + 3:6 * k + 6, 6 * k + 3:6 * k + 6] = (R * m.body_inertia[b]) @ R.T
        close = self.was is not None and d.time - self.when < 1.5 * DT
        other = (M @ (now - self.was) / DT if close else 0.0) - self.gave       # what else pushed, a step ago
        A, rhs, all_ = M.copy(), M @ now + DT * other, []
        for one, r1, two, r2, x, K, D in sets:
            J = np.zeros((len(x), 3, 6 * n))
            for b, r, sign in ((one, r1, 1.0), (two, r2, -1.0)):
                if b is None:
                    continue
                k = 6 * self.ids.index(b)
                J[:, [0, 1, 2], [k, k + 1, k + 2]] = sign
                J[:, 0, k + 4], J[:, 0, k + 5] = sign * r[:, 2], -sign * r[:, 1]
                J[:, 1, k + 3], J[:, 1, k + 5] = -sign * r[:, 2], sign * r[:, 0]
                J[:, 2, k + 3], J[:, 2, k + 4] = sign * r[:, 1], -sign * r[:, 0]
            G = D + DT * K
            A += DT * np.einsum("pia,pi,pib->ab", J, G, J)
            rhs -= DT * np.einsum("pia,pi->a", J, K * x)
            all_.append((J, G, K * x))
        then = np.linalg.solve(A, rhs)
        self.was, self.when = now, d.time
        return [-(kx + G * (J @ then)) for J, G, kx in all_]


class Stop(Exception):
    pass


class Build(run.Trial):
    def __init__(self, arm, place, sense, shift, turn, seed, fault=None, film=None):
        self.sense = sense
        self.est = (np.zeros(2), 0.0)                # the plan's idea of the base's shift and turn
        self.ready = False
        self.took = None
        super().__init__(arm, place, "nest", shift, turn, seed, fault if fault in ("no vacuum", "fat screw") else None, film)
        self.fault = fault
        m, d = self.m, self.d
        self.board, self.nose = m.body("board").id, m.body("nose").id
        self.steps = []
        self.cup_board = None
        c = CUP_AT[:, None, :] + np.array(fact("board", "cup_r"))[:, None, None] * np.array([[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0]])[None]
        self.cup_local = c.reshape(-1, 3) - MID
        off = c.reshape(-1, 3) - GRIP
        self.cup_tool = off * [1, -1, 1] + [0, 0, run.NOSE]
        # the pads under the board: a grid of points over the blocks, each with its share of their area
        self.pad, self.pad_area = pad_patches()
        self.pad_top = next(p["z"][1] for p in SOLIDS["base"]["prisms"] if p["what"] == "a block") * MM
        self.pad_off = self.rng.uniform(-1, 1) * fact("pad", "off")
        self.lid_gap = self.rng.uniform(-1, 1) * fact("pad", "off")
        self.pad_stuck = np.full((len(self.pad), 2), np.nan)
        self.held_as, self.turned = None, {}
        self.springs = Springs(self, [self.board, self.lid])
        # the pads between the lid's pedestals and the parts
        feet = []
        for p in run.PEDESTALS:
            under = [q for q in SOLIDS["parts"] if abs(q["z"][1] + 1.0 - p["z"][0]) < 0.02 and p["x"][0] < q["x"][1] and q["x"][0] < p["x"][1] and p["y"][0] < q["y"][1] and q["y"][0] < p["y"][1]]
            if under:
                a = (p["x"][1] - p["x"][0]) * (p["y"][1] - p["y"][0]) * MM ** 2
                feet.append(((p["x"][0] + p["x"][1]) / 2 * MM, (p["y"][0] + p["y"][1]) / 2 * MM, p["z"][0] * MM, under[0]["z"][1] * MM, a))
        f = np.array(feet)
        self.foot_lid = np.column_stack([f[:, 0] - LONG / 2, f[:, 1] - WIDE / 2, f[:, 2] - LID_TOP])
        self.foot_board = np.column_stack([f[:, 0], f[:, 1], f[:, 3]]) - MID
        self.foot_area = f[:, 4]
        self.foot_stuck = np.zeros(len(f), bool)
        self.tack = fact("pad", "tack")
        self.last, self.in_header = {}, {n: np.zeros(6) for n in HEADERS}
        self.on_lid, self.on_board, self.from_lid, self.cup_was = np.zeros(6), np.zeros(6), np.zeros((2, 6)), False
        self.cup = m.body("cup2").id
        self.pad_push = 0.0                          # the pads' total push on the board, N
        self.pad_touch, self.lid_pads = 0.0, [0, 0]  # the share of the pads' area that touches the board; the lid's pads that touch their parts
        self.contacts = {n: ["", 0.0] for n in HEADERS}      # how each header's contacts hold its plug, and with what force, N, out being more than 0
        self.line = {n: m.tendon(f"grip{n}").id for n in HEADERS}
        self.plug_id = {n: m.body(f"plug{n}").id for n in HEADERS}
        self.foot_on = None                          # the header that the gripper's foot presses on
        self.tie_now("btray", self.board, m.body("board").pos, [1, 0, 0, 0])
        if BOARD_SCREWS:
            for i in range(len(SITES)):
                self.pin_to_world(m.equality(f"nylhold{i}").id, m.body(f"nyl{i}").id, m.body(f"nyl{i}").pos, [1, 0, 0, 0])
        self.probe = m.geom("probe").id
        m.geom_contype[self.probe] = 0
        self.begin(place)
        self.ready = True
        mujoco.mj_forward(m, d)

    @staticmethod
    def made(arm, foot, way, shift, turn, fault, yaw):
        return model(arm, foot, shift, turn, fault, yaw)

    def begin(self, place):
        """It starts with the screwdriver over the lid's tray, above the posts; run.py starts lower, with the lid's cups."""
        d = self.d
        self.tool_is("drv")
        self.site = "drv"
        self.q, far, lean = self.r.solve("drv", TRAY + MIDDLE + [0, 0, SAFE + 0.03], self.yaw["drv"], self.q, 200, 0.002)
        if far > 2e-4 or lean > 2e-3:
            raise RuntimeError(f"the arm does not start where the plan does: {far / MM:.1f} mm away")
        self.at, self.before = self.r_now("drv"), self.q.copy()
        d.qpos[self.r.adr], d.ctrl[self.act] = self.q, self.q

    # -- small tools
    def tool_is(self, which):
        """The change of tool is declared: only the one in use has weight and is drawn."""
        weight = {"vac": run.CELL["vacuum"]["tool_mass"]["value"], "drv": run.CELL["driver"]["tool_mass"]["value"], "cup2": 0.5, "grip": 0.9}
        m = self.m
        for body in ("vac", "drv", "cup2"):
            b = m.body(body).id
            on = body == which or (body == "drv" and which == "grip")
            m.body_mass[b] = weight[which] if on else 1e-4
            for g in range(m.ngeom):
                here = m.geom_bodyid[g]
                if here == b or (body == "drv" and here == m.body("nose").id):
                    name = m.geom(g).name
                    show = on and name != "probe" and (name.startswith("finger") == (which == "grip") or name == "drv_can")
                    m.geom_rgba[g, 3] = 1.0 if show else 0.0
                    if name != "probe":
                        m.geom_group[g] = 0 if show else 4
        side, along = fact("plug", "stiff") if which == "grip" else run.fact("driver", "nose_stiff")
        for name, k in (("nx", side), ("ny", side), ("nz", along)):
            j = m.joint(name)
            m.jnt_stiffness[j.id] = k
            m.dof_damping[j.dofadr[0]] = 12.0 * math.sqrt(k / 8000.0) if name != "nz" else 12.0 * math.sqrt(k / 4000.0)
        turn = fact("plug", "stiff_turn") if which == "grip" else run.fact("driver", "nose_turn")
        for name in ("nrx", "nry"):
            j = m.joint(name)
            m.jnt_stiffness[j.id] = turn
            m.dof_damping[j.dofadr[0]] = 0.006 * math.sqrt(turn / run.fact("driver", "nose_turn"))
        self.along = along
        self.tool = which
        self.site = {"vac": "vac", "drv": "drv", "grip": "drv", "cup2": "cup2"}[which]
        self.yaw["cup2"] = 0.0

    def go(self, site, p, speed):
        """As in run.py, but over the nest's posts, never between them, when it goes to another place."""
        if site != self.site:
            self.site = site
            self.at = self.r_now(site)
            self.swing()
        for q in over(self.at, np.array(p, float)):
            super().go(site, q, self.pace(np.linalg.norm(q - self.at), speed))

    @staticmethod
    def pace(far, speed):
        """The speed asked for, or less where the way is too short to reach it without speeding up too hard."""
        return min(speed, math.sqrt(fact("arm", "accel") * max(far, 1e-6) / (6 / 2.25)))

    def swing(self):
        """The wrist turns the tool at a set rate; the plan alone would have it there in a few ticks."""
        site, want = self.site, self.yaw[self.site]
        self.r.d.qpos[self.r.adr] = self.q
        mujoco.mj_kinematics(self.r.m, self.r.d)
        R = self.r.d.site_xmat[self.r.m.site(site).id].reshape(3, 3) @ run.DOWN.T
        now = math.atan2(R[1, 0], R[0, 0])
        turn = (want - now + math.pi) % (2 * math.pi) - math.pi
        ticks = int(1.5 * abs(turn) / fact("arm", "turn") / TICK)
        for k in range(ticks):
            u = (k + 1) / ticks
            self.yaw[site] = now + turn * u * u * (3 - 2 * u)
            self.step()
        self.yaw[site] = want

    def take(self, which):
        """Up out of the way, the tool changed, and on from there."""
        if self.ready:
            if self.at[2] < SAFE - 0.001:
                self.go(self.site, [*self.at[:2], SAFE], 0.6)
            self.tool_is(which)
            self.at = self.r_now(self.site)
            self.swing()

    def at_base(self, p):
        s, a = self.est
        q = np.asarray(p, float) - MIDDLE
        return NEST + MIDDLE + [s[0], s[1], 0] + rotz(a) @ q

    def tie_now(self, eq, body, pos, quat_):
        self.pin_to_world(self.m.equality(eq).id, body, pos, quat_)

    def in_board(self, p):
        return self.d.xmat[self.board].reshape(3, 3).T @ (p - self.d.xpos[self.board])

    def board_off(self):
        """How far each corner of the board is from its place in the box, mm: across x, across y, up."""
        rows = []
        for x in (-SIZE[0] / 2, SIZE[0] / 2):
            for y in (-SIZE[1] / 2, SIZE[1] / 2):
                c = np.array([x, y, 0])
                s = self.in_base(self.d.xpos[self.board] + self.d.xmat[self.board].reshape(3, 3) @ c)
                rows.append([round(float(v) / MM, 3) for v in s - MID - c])
        return rows

    # -- the forces that are formulas
    def still(self, what, *poses):
        """Whether nothing in `poses` has moved since the last time these forces were worked out, by more than would change
        them by about half a newton (NEAR). A force stands until then: it saves half the time."""
        now = np.concatenate(poses)
        last = self.last.get(what)
        if last is not None and np.abs(now - last).max() < NEAR.get(what, 1e-7):
            return True
        self.last[what] = now
        return False

    def step(self, rounds=1):
        for _ in range(rounds):
            self.rouse()
            super().step()

    def rouse(self):
        """Wakes each body whose hold on the world was changed since the last step. MuJoCo leaves a sleeping body where it
        is when its hold moves, and lets it snap across when something touches it: the board screws stayed in their holes
        after they were out, and threw the board down when the cups came."""
        m, d = self.m, self.d
        now = np.column_stack([m.eq_data, d.eq_active])
        if self.held_as is None or not np.array_equal(now, self.held_as):
            rows = range(m.neq) if self.held_as is None else np.nonzero((now != self.held_as).any(1))[0]
            for e in rows:
                if m.eq_objtype[e] != mujoco.mjtObj.mjOBJ_BODY:
                    continue
                for b in (m.eq_obj1id[e], m.eq_obj2id[e]):
                    tree = m.body_treeid[b]
                    if tree >= 0 and d.tree_asleep[tree] >= 0:
                        d.qvel[m.tree_dofadr[tree]] = 1e-9            # a speed that is not zero wakes it, and all that fell asleep with it
            self.held_as = now

    def forces(self):
        d = self.d
        if not self.ready:
            super().forces()
            return
        lid, board, base = (np.concatenate([d.xpos[b], d.xquat[b]]) for b in (self.lid, self.board, self.base))
        if self.cups is not None or not self.still("lid", lid, base):
            super().forces()
            self.on_lid = d.xfrc_applied[self.lid].copy()
            if not np.isnan(self.stick).all():               # the foam's own damping, which run.py leaves almost out
                mujoco.mj_objectVelocity(self.m, d, mujoco.mjtObj.mjOBJ_BODY, self.lid, self.v6, 0)
                self.on_lid[:2] -= FOAM_DAMP * self.v6[3:5]
                self.on_lid[5] -= FOAM_DAMP * 0.01 * self.v6[2]
            self.last.pop("lid", None) if self.cups is not None else None
        else:
            self.push[:] = 0
        if not self.still("pads", board, base) or not self.still("feet", lid, board):
            self.on_board, self.from_lid = self.pads()
        d.xfrc_applied[self.lid] = self.on_lid + self.from_lid[1]
        total = self.on_board + self.from_lid[0]
        if self.cup_board is not None:
            total = total + self.cups_on_board()
        elif self.cup_was:
            d.xfrc_applied[self.cup] = 0
        self.cup_was = self.cup_board is not None
        for n in HEADERS:
            self.in_header[n] = self.contact(n)
            total = total + self.in_header[n]
        if HEADERS:
            total = total + self.foot()
        d.xfrc_applied[self.board] = total

    def pads(self):
        """The gap pads: under the board on the box's blocks, and on the lid's pedestals over the parts. Each patch pushes
        when it is squeezed, sticks, and lets go when it is peeled. Gives (what the board feels from below, (what it feels
        from the lid, what the lid feels))."""
        d = self.d
        self.pad_push, self.pad_touch, self.lid_pads = 0.0, 0.0, [0, 0]
        t, sets, on_board, on_lid = PAD_THICK, [], np.zeros(6), np.zeros((2, 6))
        Rb, pb = d.xmat[self.base].reshape(3, 3), d.xpos[self.base]
        under = abs(self.in_base(d.xpos[self.board])[2] - AT[2]) < 0.004
        near = d.xpos[self.lid][2] - d.xpos[self.board][2] - (LID_TOP - AT[2])
        over = abs(near) < 0.003 and np.abs(self.in_base(d.xpos[self.lid])[:2] - MIDDLE[:2]).max() < 0.01
        if under:
            a = self.pad_area
            spot, arm, _ = self.moving(self.board, self.pad)
            s = (spot - pb) @ Rb
            gap = s[:, 2] - self.pad_top - self.pad_off          # how much room the pad has
            touching, stuck = gap < t, ~np.isnan(self.pad_stuck[:, 0])
            gone = stuck & (gap - t > 0.0004)                    # peeled off
            self.pad_stuck[gone] = np.nan
            fresh = touching & ~stuck
            self.pad_stuck[fresh] = s[fresh, :2]
            on = ~np.isnan(self.pad_stuck[:, 0])
            K = np.array([PAD_SHEAR, PAD_SHEAR, PAD_STIFF]) * a[:, None] / t
            D = 2 * PAD_LOSS * np.sqrt(K.sum(0) * BOARD_MASS) * (a / a.sum())[:, None]
            self.pad_touch = float(a[touching].sum() / a.sum())
            x = np.column_stack([np.where(on[:, None], s[:, :2] - self.pad_stuck, 0.0), np.where(on, gap - t, 0.0)])
            sets.append((self.board, arm, None, None, x @ Rb.T, K * on[:, None], D * on[:, None]))
        else:
            self.pad_stuck[:] = np.nan
        if over:
            pl, al, _ = self.moving(self.lid, self.foot_lid)
            pq, aq, _ = self.moving(self.board, self.foot_board)
            wide = pl[:, 2] - pq[:, 2] - self.lid_gap - t
            self.lid_pads = [int((wide < 0).sum()), len(wide)]
            self.foot_stuck |= wide < 0
            self.foot_stuck &= wide < 0.0004
            K = np.zeros((len(wide), 3))
            K[:, 2] = PAD_STIFF * self.foot_area / t * self.foot_stuck
            D = 2 * PAD_LOSS * np.sqrt(K * K[:, 2].sum() * 0.25) / math.sqrt(len(wide))
            sets.append((self.lid, al, self.board, aq, np.column_stack([np.zeros((len(wide), 2)), wide]), K, D))
        else:
            self.foot_stuck[:] = False
        if not sets:
            self.springs.gave[:] = 0
            return on_board, on_lid
        got = self.springs.solve(sets)
        if under:
            f = got[0] @ Rb
            f[:, 2] = np.where(on, np.maximum(f[:, 2], -self.tack * a), 0.0)
            size, cap = np.hypot(f[:, 0], f[:, 1]), self.tack * a + 0.5 * np.maximum(f[:, 2], 0)
            slips = on & (size > cap)
            if slips.any():
                f[slips, :2] *= (cap[slips] / size[slips])[:, None]
                self.pad_stuck[slips] = (s[:, :2] + f[:, :2] / (PAD_SHEAR * a / t)[:, None])[slips]
            self.pad_push = float(f[:, 2].sum())
            f = f @ Rb.T
            on_board = np.concatenate([f.sum(0), self.moment(arm, f)])
        if over:
            f = got[-1]
            f[:, 2] = np.where(self.foot_stuck, np.maximum(f[:, 2], -self.tack * self.foot_area), 0.0)
            on_lid = np.array([np.concatenate([-f.sum(0), -self.moment(aq, f)]), np.concatenate([f.sum(0), self.moment(al, f)])])
        self.springs.gave[:6], self.springs.gave[6:] = on_board + on_lid[0], on_lid[1]
        return on_board, on_lid

    def cups_on_board(self):
        """The cups on the board's tall parts."""
        d = self.d
        head, ah, vt = self.moving(self.cup, self.cup_tool)
        spot, al, vl = self.moving(self.board, self.cup_local)
        pull = (head - spot - self.cup_board) * CUP_K + (vt - vl) * CUP_C
        each = pull[:, 2].reshape(-1, 4).sum(1)
        self.cup_peak = max(self.cup_peak, float(each.max()))
        if (each > CUP_HOLD).any() or self.fault == "no vacuum":
            self.cup_board = None
            self.log.append(("a cup let go of the board", round(d.time, 3)))
            d.xfrc_applied[self.cup] = 0
            return np.zeros(6)
        self.push = -pull.sum(0)
        d.xfrc_applied[self.cup] = np.concatenate([self.push, -self.moment(ah, pull)])
        return np.concatenate([pull.sum(0), self.moment(al, pull)])

    def contact(self, n):
        """The contacts inside one header. They hold the plug fast until the load on them passes a set force, and then let it
        slide with that force. The solver finds the force, so that it answers in the same step when the gripper lets go: a
        formula outside it threw the plug back 1.2 mm in that one step. Gives what the board feels beside the solver's."""
        d, m, b = self.d, self.m, self.plug_id[n]
        R = d.xmat[self.board].reshape(3, 3)
        up = d.xpos[b] - d.xpos[self.board] - R @ SEAT[n]
        line, (how, f) = self.line[n], self.contacts[n]
        if float(up @ R[:, 2]) >= DEEP[n] - BITE or math.hypot(up[0], up[1]) >= 0.002:
            if how:
                m.tendon_frictionloss[line], m.tendon_range[line], self.contacts[n] = 0.0, [0, 3], ["", 0.0]
            return np.zeros(6)
        speed = float(d.ten_velocity[line])
        most = PLUG_PUSH if speed <= 0 else PLUG_PULL
        if how == "held" and (f > PLUG_PUSH or f < -PLUG_PULL):
            how = "slides"
            m.tendon_range[line], m.tendon_frictionloss[line] = [0, 3], PLUG_PUSH if f > 0 else PLUG_PULL
        elif how == "slides" and abs(speed) < 0.0005 and abs(f) < 0.98 * m.tendon_frictionloss[line]:
            how = "held"
            m.tendon_range[line], m.tendon_frictionloss[line] = [d.ten_length[line] - 1e-7, d.ten_length[line] + 1e-7], 0.0
        elif how != "held":
            how, m.tendon_frictionloss[line] = "slides", most
        self.contacts[n][0] = how
        return np.zeros(6)

    def foot(self):
        """The sprung foot between the gripper's fingers: it pushes the header down with a set force while the plug is
        pulled, and the arm feels that push. Gives what the board feels."""
        d, n = self.d, self.foot_on
        arm = self.drv
        d.xfrc_applied[arm] = 0
        if n is None:
            return np.zeros(6)
        push = d.xmat[self.board].reshape(3, 3)[:, 2] * -FOOT
        at = d.xpos[self.board] + d.xmat[self.board].reshape(3, 3) @ SEAT[n]
        d.xfrc_applied[arm] = np.concatenate([-push, np.cross(at - d.xipos[arm], -push)])
        return np.concatenate([push, np.cross(at - d.xipos[self.board], push)])

    def after(self):
        d = self.d
        for n, (how, _) in self.contacts.items():
            if how:
                line = self.line[n]
                kind = mujoco.mjtConstraint.mjCNSTR_LIMIT_TENDON if how == "held" else mujoco.mjtConstraint.mjCNSTR_FRICTION_TENDON
                at = np.nonzero((d.efc_type == int(kind)) & (d.efc_id == line))[0]
                f = float(d.efc_force[at].sum()) if len(at) else 0.0
                self.contacts[n][1] = -f if how == "held" and d.ten_length[line] > self.m.tendon_range[line].mean() else f      # a limit pushes one way

    # -- finding the base
    def touch_off(self):
        """Three touches on the rim's edge. Each reads the arm's own position when the nose's spring gives 0.2 mm."""
        self.take("drv")
        ex, _, uy = fact("touch", "at")
        z = 0.0472
        spots = [(np.array([ex, 0, z]), np.array([0, 1.0, 0])), (np.array([LONG - ex, 0, z]), np.array([0, 1.0, 0])), (np.array([0, uy, z]), np.array([1.0, 0, 0]))]
        r, trip = 0.002, fact("touch", "trip")
        self.m.geom_contype[self.probe] = 2048
        read = []
        jx, jy = self.m.joint("nx").qposadr[0], self.m.joint("ny").qposadr[0]
        t0 = self.d.time
        for p, way in spots:
            start = NEST + p - way * (r + 0.006)
            self.go("drv", start + [0, 0, 0.09], 0.6)
            self.go("drv", start, 0.15)
            self.settle()
            zero = np.array([self.d.qpos[jx], self.d.qpos[jy]])
            far = 0.0
            while np.hypot(*(np.array([self.d.qpos[jx], self.d.qpos[jy]]) - zero)) < trip:
                far += fact("touch", "speed") * TICK
                self.at = start + way * far
                self.step()
                if far > 0.014:
                    self.m.geom_contype[self.probe] = 0
                    return False
            here = self.d.site_xpos[self.m.site("drv").id] - self.astray      # what the arm's own joints say
            read.append(float((here - NEST) @ way) + r - trip + self.rng.normal(0, fact("touch", "noise")) * MM)
            self.go("drv", start, 0.05)
            self.wait(0.05)
            self.go("drv", start + [0, 0, 0.09], 0.3)
        self.m.geom_contype[self.probe] = 0
        a = math.atan2(read[1] - read[0], LONG - 2 * ex)
        # the rim's edges about the base's middle: solve for the shift with the turn known
        half = np.array([LONG / 2, WIDE / 2])
        sy = read[0] - half[1] + half[1] / math.cos(a) - math.tan(a) * (ex - half[0])
        sx = read[2] - half[0] + half[0] / math.cos(a) + math.tan(a) * (uy - half[1])
        c = np.array([sx, sy])
        self.est = (c, a)
        self.note("find the base", "done", "", t0, touches_mm=[round(v / MM, 3) for v in read], thinks={"shift_mm": [round(float(v) / MM, 3) for v in c], "turn_deg": round(math.degrees(a), 4)})
        return True

    def note(self, step, did, why, t0, **more):
        self.steps.append({"step": step, "did": did, "why": why, "from_s": round(t0, 2), "seconds": round(self.d.time - t0, 1), **more})

    # -- the board
    def board_in(self):
        t0 = self.d.time
        self.take("cup2")
        self.cup_peak = 0.0
        home = GRIP - MID
        self.go("cup2", BOARD_AT + home + [0, 0, 0.05], 0.6)
        self.go("cup2", BOARD_AT + home, 0.12)
        self.settle()
        self.hold_board()
        self.d.eq_active[self.m.equality("btray").id] = 0
        self.wait(0.2)
        weight = fact("board", "mass") * 9.81
        self.go("cup2", BOARD_AT + home + [0, 0, CLEAR], 0.2)
        path = [[0.0, 0.07, 0.0], [0.0, 0.004, 0.0]]
        if not PARKS:                               # revision A: under the panel connectors, tilted
            rows = run.load("results/cell/board-in.json")["connectors fitted"]["path_y_z_tilt"]
            path = [[a * MM, b * MM, c] for a, b, c in rows if b > 3.0]
        first = path[0]

        def pose(y, z, tilt):
            """The tool's place for a board that stands y off and z up from its seat, tipped about its long side."""
            R = np.array([[1, 0, 0], [0, math.cos(math.radians(tilt)), -math.sin(math.radians(tilt))], [0, math.sin(math.radians(tilt)), math.cos(math.radians(tilt))]])
            self.r.tip = R
            return self.at_base(MID + np.array([0, y, z]) + R @ home)
        self.yaw["cup2"] = self.est[1]
        far = pose(0, 0.1, 0.0)
        self.go("cup2", far, 0.35)
        if first[2]:                                # tip it in the air
            for k in range(1, 101):
                self.at = pose(first[0] * k / 100, 0.1 + (first[1] - 0.1) * k / 100, first[2] * k / 100)
                self.step(2)
        self.wait(0.2)
        give = np.zeros(2)
        stopped = ""
        last = path[0] if first[2] else [0.0, 0.1, 0.0]
        for y, z, tilt in path:
            gone = math.hypot(y - last[0], z - last[1]) + abs(math.radians(tilt - last[2])) * 0.06
            for k in range(1, max(1, int(gone / 0.04 / TICK)) + 1):
                u = k / max(1, int(gone / 0.04 / TICK))
                want = pose(*[a + (b - a) * u for a, b in zip(last, (y, z, tilt))])
                stopped = self.ease(want, give, weight, 14.0)
                if stopped:
                    break
            last = (y, z, tilt)
            if stopped:
                break
        low = last[1]
        while not stopped and low > -0.0012:        # the last few millimetres by feel
            low -= 0.012 * TICK
            stopped = self.ease(pose(0, low, 0), give, weight, 9.0)
        self.wait(0.2)
        if self.cup_board is not None:
            self.cup_board = None
        self.wait(0.2)
        self.go("cup2", self.at + [0, 0, 0.08], 0.2)
        self.r.tip = np.eye(3)
        self.wait(0.2)
        off = self.board_off()
        self.note("board in", "", stopped if stopped == "dropped" else "", t0, corners_mm=off, cup_peak_n=round(self.cup_peak, 1), pad_push_n=round(self.pad_push, 1), pad_off_mm=[round(self.pad_off / MM, 3), round(self.lid_gap / MM, 3)])
        return stopped != "dropped" and all(c < 0.4 for _, _, c in off)      # it feels how low the board is, and not how far off it lies

    def ease(self, want, give, weight, most):
        """One tick towards a pose, giving way sideways to what the cups feel, and stopping when something carries the board."""
        feel = self.push + [0, 0, weight]
        if np.hypot(feel[0], feel[1]) > 0.7:
            give += np.clip(feel[:2], -10, 10) * TICK / 700.0
        self.at = want + [give[0], give[1], 0]
        self.step()
        if self.cup_board is None:
            return "dropped"
        return "carried" if feel[2] > most else ""

    def hold_board(self):
        cup = self.m.body("cup2").id
        head = self.moving(cup, self.cup_tool)[0]
        spot = self.moving(self.board, self.cup_local)[0]
        self.cup_board = (head - spot)              # each cup takes its transformer as it finds it

    # -- the plugs
    def grip_plug(self, n):
        """The gripper comes down over a plug, closes, and holds it. Closing centres the plug between the fingers."""
        m, d = self.m, self.d
        b = self.plug_id[n]
        nose = d.site_xpos[m.site("nose").id]
        off = d.xmat[b].reshape(3, 3).T @ (nose - d.site_xpos[m.site(f"plug{n}").id])
        half = plug_shape(n)[1][2]
        if abs(off[1]) > fact("plug", "open"):
            return round(float(off[1]) / MM, 3)
        eq = m.equality(f"take{n}").id
        R = d.xmat[self.nose].reshape(3, 3)
        centred = d.xpos[b] + d.xmat[b].reshape(3, 3) @ np.array([0, off[1], 0])
        m.eq_data[eq, 3:6] = 0
        rel, inv = np.zeros(4), np.zeros(4)
        mujoco.mju_negQuat(inv, d.xquat[b])
        mujoco.mju_mulQuat(rel, inv, d.xquat[self.nose])
        m.eq_data[eq, 6:10] = rel
        # weld: the data say where body1 stands in body2's frame, so the plug is body1 and the nose body2
        m.eq_data[eq, 0:3] = R.T @ (centred - d.xpos[self.nose])
        d.eq_active[eq] = 1
        return None

    def plug_out(self, n):
        """How far a plug stands out of its header, and how far off it is across, mm."""
        d = self.d
        row, _ = header(n)
        s = self.in_board(d.xpos[self.plug_id[n]]) - (row - MID + [0, 0, fact("plug", "shroud")[1]])
        return [round(float(v) / MM, 3) for v in s]

    def plug_in(self, n):
        m, d = self.m, self.d
        t0 = d.time
        self.take("grip")
        self.yaw["drv"] = self.yaw_drv + self.est[1]
        row, half = header(n)
        z1 = plug_shape(n)[1][4]
        park = np.array([PARKS[n][0], PARKS[n][1], PARKS[n][2] + z1])
        home = row + [0, 0, fact("plug", "shroud")[1] + z1]
        self.go("drv", self.at_base(park + [0, 0, 0.05]), 0.6)
        self.go("drv", self.at_base(park), 0.12)
        self.settle()
        miss = self.grip_plug(n)
        if miss is not None:
            self.note(f"plug {n}", "failed", "a finger comes down on the plug", t0, off_mm=miss)
            return False
        d.eq_active[m.equality(f"park{n}").id] = 0
        self.wait(0.25)
        tall = fact("plug", "shroud")[2] - fact("plug", "shroud")[1]
        up = tall + 0.004
        self.go("drv", self.at_base(np.array([park[0], park[1], home[2] + up])), 0.08)
        self.go("drv", self.at_base(home + [0, 0, up]), 0.08)
        self.settle(0.0003)
        jz, along = m.joint("nz").qposadr[0], self.along
        target, press, look, peak = self.at.copy(), 0.0, 0.0, 0.0
        began = d.time
        depth0 = None
        while d.time - began < 9.0:
            press = -d.qpos[jz] * along
            peak = max(peak, press)
            out = self.plug_out(n)[2]
            if press > (fact("plug", "press") if self.fault != "weak push" else 12.0):
                if out > tall / MM - 1.5 and look < 4.0:      # it stands on the shroud's edge: look round in a growing square
                    look += TICK
                    a, r = 2 * math.pi * 1.2 * look, min(0.0005 * look, 0.0016)
                    self.at[:2] = target[:2] + [r * math.cos(a), r * math.sin(a)]
                    target[2] += 0.004 * TICK
                    self.at[2] = target[2]
                    self.step()
                    continue
                target[2] += 0.95 * press / along                # it stops pushing before it lets go
                self.go("drv", target, 0.05)
                break
            target[2] -= (0.012 if out > tall / MM - 1.5 else 0.02) * TICK
            self.at[2] = target[2]
            self.step()
        self.wait(0.1)
        d.eq_active[m.equality(f"take{n}").id] = 0
        self.wait(0.1)
        self.go("drv", self.at + [0, 0, 0.06], 0.15)
        self.wait(0.1)
        out = self.plug_out(n)
        self.note(f"plug {n}", "", "", t0, out_mm=out[2], across_mm=out[:2], press_n=round(peak, 1), looked_s=round(look, 2), bend_mm=self.wire_bend(n), board_mm=self.board_off())
        return out[2] < 1.0

    def wire_bend(self, n):
        """The tightest bend of a header's two wires, as a radius in mm."""
        d, best = self.d, 999.0
        for k in (0, 1):
            pts = np.array([d.xpos[self.m.body(f"w{n}{k}_{i}").id] for i in range(fact("wire", "pieces"))])
            for a, b, c in zip(pts, pts[1:], pts[2:]):
                u, v = b - a, c - b
                ang = math.acos(max(-1, min(1, u @ v / np.linalg.norm(u) / np.linalg.norm(v))))
                if ang > 1e-3:
                    best = min(best, (np.linalg.norm(u) + np.linalg.norm(v)) / 2 / ang / MM)
        return round(float(best), 1)

    def wire_high(self):
        """The highest point of any wire over the base's underside, mm, and whether one lies over the rim."""
        top, over = 0.0, False
        for n in HEADERS:
            for k in (0, 1):
                for i in range(fact("wire", "pieces")):
                    s = self.in_base(self.d.xpos[self.m.body(f"w{n}{k}_{i}").id])
                    top = max(top, s[2] / MM)
                    over = over or not (IN[0][0] < s[0] < IN[0][1] and IN[1][0] < s[1] < IN[1][1])
        return round(float(top), 1), over

    # -- the lid and its screws, from run.py
    def lid_on(self):
        t0 = self.d.time
        self.take("vac")
        self.yaw["vac"] = 0.0
        self.go("vac", TRAY + MIDDLE + [0, 0, LID_TOP + 0.05], 0.6)
        high = self.wire_high() if HEADERS else (0.0, False)
        said = self.place_lid()
        got = self.state()
        self.note("lid on", "" if said == "placed" else "failed", {"placed": "", "dropped": "the cups let go", "stopped high": "the lid stands on something"}[said], t0, corners_mm=got["corners_mm"], stopped_mm=self.stopped, wire_top_mm=high[0], wire_over_rim=high[1])
        return said == "placed"

    def screws_in(self, kind, order, name):
        t0 = self.d.time
        self.take("drv")
        self.yaw["drv"] = self.yaw_drv + self.est[1]
        rows = [self.turn_screw(i, kind) for i in order]
        self.wait(0.2)
        for s in rows:
            tag = "" if kind.name == "screw" else kind.name
            b = self.m.body(f"{kind.name}{s['screw'] - 1}").id
            x, y, _ = kind.holes[s["screw"] - 1]
            under = self.lid_points(np.array([[x - LONG / 2, y - WIDE / 2, 0.0]]))[0] if not tag else self.d.xpos[self.board] + self.d.xmat[self.board].reshape(3, 3) @ (np.array([x, y, kind.top]) - MID)
            s["head_off_mm"] = round(float(self.d.xpos[b][2] - under[2]) / MM, 3) if not s["why"] else None
        self.turned[kind.name] = {s["screw"] - 1: s["turns"] for s in rows if not s["why"]}
        more = {"corners_mm": self.state()["corners_mm"]} if kind.name == "screw" else {"board_mm": self.board_off()}
        self.note(name, "", "; ".join(sorted({s["why"] for s in rows if s["why"]})), t0, screws=sorted(rows, key=lambda s: s["screw"]), pad_push_n=round(self.pad_push, 1), pads_touch=round(self.pad_touch, 3), lid_pads=self.lid_pads, **more)
        return not any(s["why"] for s in rows)

    # -- the teardown
    def screws_out(self, kind, order, name):
        m, d = self.m, self.d
        t0 = d.time
        self.take("drv")
        self.yaw["drv"] = self.yaw_drv + self.est[1]
        tag = "" if kind.name == "screw" else kind.name
        rows = []
        for i in order:
            body, hold = m.body(f"{kind.name}{i}").id, m.equality(f"{tag}hold{i}").id
            say = {"screw": i + 1, "found": False, "looked_mm": 0.0, "why": ""}
            x, y, _ = kind.holes[i]
            top = self.at_base(np.array([x, y, kind.top + kind.size["head_h"]]))
            self.go("drv", top + [0, 0, 0.03], 0.5)
            self.go("drv", top, 0.12)
            self.settle()
            look = 0.0
            while look < 6.0:
                gap = np.hypot(*(d.site_xpos[m.site("drv").id] - d.xpos[body])[:2])
                if gap < fact("release", "socket"):
                    say["found"] = True
                    break
                look += TICK
                a, r = 2 * math.pi * 1.5 * look, min(0.0002 * look, fact("release", "search"))
                self.at[:2] = top[:2] + [r * math.cos(a), r * math.sin(a)]
                self.step()
            say["looked_mm"] = round(float(np.hypot(*(self.at - top)[:2])) / MM, 2)
            if not say["found"]:
                say["why"] = "the bit does not find the socket"
                self.go("drv", self.at + [0, 0, 0.03], 0.3)
                rows.append(say)
                continue
            start, q0 = d.xpos[body].copy(), d.xquat[body].copy()
            turns = self.turned[kind.name][i] + 0.3
            lead = self.at[2] - start[2]
            n = int(turns / kind.speed / TICK)
            for k in range(n):
                up = kind.size["pitch"] * turns * (k + 1) / n
                self.pin_to_world(hold, body, start + [0, 0, up], q0)
                self.at[2] = start[2] + up + lead
                self.step()
            self.go("drv", self.at + [0, 0, 0.0], 0.3)
            # the nose's vacuum lifts it out and sets it back in the stand
            lift = d.xpos[body] - d.site_xpos[m.site("drv").id] + self.astray
            for p in (top + [0, 0, 0.05], kind.at(i) + [0, 0, kind.size["head_h"] + 0.04], kind.at(i) + [0, 0, kind.size["head_h"]]):
                for q in over(self.at, p):
                    begin = self.at.copy()
                    ticks = max(1, int(1.5 * np.linalg.norm(q - begin) / self.pace(np.linalg.norm(q - begin), 0.6) / TICK))
                    for k in range(ticks):
                        u = (k + 1) / ticks
                        self.at = begin + (q - begin) * (u * u * (3 - 2 * u))
                        self.pin_to_world(hold, body, self.at + lift, [1, 0, 0, 0])
                        self.step()
            self.pin_to_world(hold, body, kind.at(i), [1, 0, 0, 0])
            self.go("drv", self.at + [0, 0, 0.04], 0.3)
            say["from_stand_mm"] = round(float(np.linalg.norm(d.xpos[body] - kind.at(i))) / MM, 2)      # where it is, and not where it was sent
            if say["from_stand_mm"] > 1.0:
                say["why"] = "the screw did not reach the stand"
            rows.append(say)
        self.note(name, "", "; ".join(sorted({s["why"] for s in rows if s["why"]})), t0, screws=sorted(rows, key=lambda s: s["screw"]))
        return not any(s["why"] for s in rows)

    def lid_off(self, name="lid off"):
        """The cups take the lid by its top and lift it. The lid's own pads, and in revision A its bond wire, hold it back."""
        t0 = self.d.time
        m, d = self.m, self.d
        self.take("vac")
        self.yaw["vac"] = self.est[1]
        top = np.array([0, 0, LID_TOP])
        on = self.at_base(MIDDLE + top)
        self.go("vac", on + [0, 0, 0.06], 0.6)
        self.go("vac", on, 0.1)
        self.settle()
        head = self.moving(self.vac, self.cup_on_tool)[0]
        R = d.xmat[self.lid].reshape(3, 3)
        self.cups = (head - d.xpos[self.lid]) @ R      # each cup takes the lid where it comes down on it
        self.cups[:, 2] = np.minimum(self.cups[:, 2], 0.0)
        self.wait(0.2)
        peak, lid0 = 0.0, d.xpos[self.lid][2]
        weight = run.lid_mass() * 9.81
        began, why = self.at.copy(), ""
        while self.at[2] < began[2] + CLEAR:
            fast = 0.01 if self.at[2] < began[2] + 0.004 else 0.06
            self.at[2] += fast * TICK
            self.step()
            pull = -self.push[2] - weight
            peak = max(peak, pull)
            if self.cups is None:
                why = "the cups let go"
                break
            if pull > 25.0 and self.at[2] > began[2] + 0.01:
                why = "the bond wire holds it"
                break
        up = (d.xpos[self.lid][2] - lid0) / MM
        off = self.board_off()
        if why:
            self.note(name, "failed", why, t0, peak_pull_n=round(peak, 1), rose_mm=round(float(up), 1), board_mm=off)
            if self.cups is not None:
                self.go("vac", began + [0, 0, 0.001], 0.05)
                self.cups = None
                self.wait(0.2)
            return False
        self.go("vac", TRAY + MIDDLE + top + [0, 0, CLEAR], 0.3)
        self.yaw["vac"] = 0.0
        self.go("vac", TRAY + MIDDLE + top + [0, 0, 0.001], 0.12)
        self.cups = None
        self.tie_now("tray", self.lid, d.xpos[self.lid].copy(), d.xquat[self.lid].copy())
        d.eq_active[m.equality("tray").id] = 1
        self.go("vac", self.at + [0, 0, 0.06], 0.3)
        self.note(name, "", "", t0, peak_pull_n=round(peak, 1), rose_mm=round(float(up), 1), board_mm=off)
        return True

    def unplug(self, n, foot):
        m, d = self.m, self.d
        t0 = d.time
        self.take("grip")
        self.yaw["drv"] = self.yaw_drv + self.est[1]
        z1 = plug_shape(n)[1][4]
        row, _ = header(n)
        home = row + [0, 0, fact("plug", "shroud")[1] + z1]
        self.go("drv", self.at_base(home + [0, 0, 0.04]), 0.6)
        self.go("drv", self.at_base(home), 0.12)
        self.settle()
        miss = self.grip_plug(n)
        if miss is not None:
            self.note(f"unplug {n}", "failed", "a finger comes down on the plug", t0, off_mm=miss)
            return False
        self.foot_on = n if foot else None
        self.wait(0.2)
        before, rise = np.array(self.board_off()), 0.0
        start = self.at.copy()
        while self.at[2] < start[2] + 0.018:
            self.at[2] += 0.02 * TICK
            self.step()
            rise = max(rise, float((np.array(self.board_off()) - before)[:, 2].max()))
        self.foot_on = None
        out = self.plug_out(n)[2]
        park = np.array([PARKS[n][0], PARKS[n][1], PARKS[n][2] + z1])
        self.go("drv", self.at_base(np.array([park[0], park[1], home[2] + 0.016])), 0.08)
        self.go("drv", self.at_base(park), 0.08)
        self.settle(0.0005)
        off = self.in_base(d.xpos[self.plug_id[n]]) - PARKS[n]
        eq = m.equality(f"park{n}").id
        d.eq_active[m.equality(f"take{n}").id] = 0
        if np.hypot(off[0], off[1]) < 0.003:            # the clip takes it
            d.eq_active[eq] = 1
        self.wait(0.15)
        self.go("drv", self.at + [0, 0, 0.06], 0.2)
        self.note(f"unplug {n}", "", "", t0, out_mm=out, board_rose_mm=round(rise, 2), parked_mm=[round(float(v) / MM, 2) for v in off], foot=bool(foot))
        return out > 7.0

    def board_out(self):
        t0 = self.d.time
        self.take("cup2")
        self.cup_peak = 0.0
        self.yaw["cup2"] = self.est[1]
        s = self.at_base(GRIP)
        self.go("cup2", s + [0, 0, 0.06], 0.6)
        self.go("cup2", s, 0.1)
        self.settle()
        self.hold_board()
        self.wait(0.2)
        began = self.at.copy()
        path = [[0, 0.1, 0]]
        rows = None if PARKS else run.load("results/cell/board-in.json")["connectors fitted"]["path_y_z_tilt"][::-1]
        why = ""
        home = GRIP - MID
        while self.at[2] < began[2] + 0.003 and not why:
            self.at[2] += 0.004 * TICK
            self.step()
            why = "a cup let go" if self.cup_board is None else ""
        if not why and PARKS:
            self.go("cup2", began + [0, 0, CLEAR], 0.12)
        elif not why:
            last = [0.0, 0.003, 0.0]
            for y, z, tilt in [[a * MM, b * MM, c] for a, b, c in rows if b > 3.0]:
                gone = math.hypot(y - last[0], z - last[1]) + abs(math.radians(tilt - last[2])) * 0.06
                n = max(1, int(gone / 0.04 / TICK))
                for k in range(1, n + 1):
                    yy, zz, a = [p + (q - p) * k / n for p, q in zip(last, (y, z, tilt))]
                    c, s_ = math.cos(math.radians(a)), math.sin(math.radians(a))
                    R = np.array([[1, 0, 0], [0, c, -s_], [0, s_, c]])
                    self.r.tip = R
                    self.at = self.at_base(MID + np.array([0, yy, zz]) + R @ home)
                    self.step()
                last = [y, z, tilt]
        if self.cup_board is None:
            self.r.tip = np.eye(3)
            self.go("cup2", self.at + [0, 0, 0.06], 0.2)
            self.note("board out", "failed", why or "a cup let go", t0, cup_peak_n=round(self.cup_peak, 1))
            return False
        else:                                       # up over the posts before it goes across
            self.go("cup2", [*self.at[:2], self.at[2] + max(0.0, NEST[2] + AT[2] + CLEAR - self.d.xpos[self.board][2])], 0.2)
            if not PARKS:                           # and level again, up there
                y, z, tilt = last
                hang = self.at - self.at_base(MID + self.r.tip @ home)
                n = int(abs(math.radians(tilt)) * 1.5 / 0.5 / TICK) + 1
                for k in range(1, n + 1):
                    u = k / n
                    c, s_ = (f(math.radians(tilt * (1 - u * u * (3 - 2 * u)))) for f in (math.cos, math.sin))
                    self.r.tip = np.array([[1, 0, 0], [0, c, -s_], [0, s_, c]])
                    self.at = self.at_base(MID + self.r.tip @ home) + hang
                    self.step()
        high = self.in_base(self.d.xpos[self.board])[2] / MM
        self.r.tip = np.eye(3)
        self.yaw["cup2"] = 0.0
        self.go("cup2", BOARD_AT + home + [0, 0, CLEAR], 0.3)
        self.go("cup2", BOARD_AT + home + [0, 0, 0.0005], 0.12)
        self.cup_board = None
        self.tie_now("btray", self.board, self.d.xpos[self.board].copy(), self.d.xquat[self.board].copy())
        self.d.eq_active[self.m.equality("btray").id] = 1
        self.go("cup2", self.at + [0, 0, 0.05], 0.2)
        self.note("board out", "", "", t0, rose_mm=round(float(high), 1), cup_peak_n=round(self.cup_peak, 1))
        return True

    # -- the whole of it
    def go_on(self, name, act):
        """One step, if the one before it went well. A step that is left out says what stopped the work."""
        if self.stuck:
            self.steps.append({"step": name, "did": "not attempted", "why": f"it needs the step before it: {self.stuck}", "seconds": 0.0})
            return False
        good = act()
        if not good:
            self.stuck = name
        if os.environ.get("CELL_SNAP"):                  # the state after each step, to look at one step again without the rest
            with open(f"{os.environ['CELL_SNAP']}-{len(self.log)}-{name.replace(' ', '-').replace(',', '')}.pkl", "wb") as f:
                pickle.dump(self, f)
        return good

    def leave(self, *names):
        """Steps of this revision that the robot does not try, and why (worlds/build.json, left)."""
        for n in names:
            self.steps.append({"step": n, "did": "not attempted", "why": FACTS["left"][REV][n], "seconds": 0.0})

    def build(self):
        self.yaw_drv = self.yaw["drv"]
        self.stuck = ""
        self.leave("connectors, cord and earth into the box")
        if self.sense == "touch" and not self.touch_off():
            self.stuck = "find the base"
        self.go_on("board in", self.board_in)
        if PARKS:
            for n in HEADERS:
                self.go_on(f"plug {n}", lambda n=n: self.plug_in(n))
        else:
            self.go_on("board screws in", lambda: self.screws_in(BOARD_SCREWS, [4, 5, 0, 3, 1, 2], "board screws in"))
            self.leave("leads into the board's terminals", "bond wire onto the lid")
        self.go_on("lid on", self.lid_on)
        self.go_on("lid screws in", lambda: self.screws_in(run.LID_SCREWS, ORDER, "lid screws in"))
        self.built = {"lid_mm": self.state()["corners_mm"], "board_mm": self.board_off(), "plugs_mm": {n: self.plug_out(n) for n in HEADERS}, "s": round(self.d.time, 1)}
        self.built_steps, self.steps = self.steps, []

    def takedown(self, tack=None):
        """Only a unit that was built can be taken apart."""
        self.t1 = self.d.time
        if self.stuck:
            return
        if self.sense == "touch":
            self.touch_off()
        if tack is not None:
            self.tack = tack
        if not PARKS:                               # the bond wire that somebody bolted on before the lid went down
            self.m.tendon_range[0, 1] = fact("release", "tether") + (LID_IN - ENDS["earth"][2])
        self.go_on("lid screws out", lambda: self.screws_out(run.LID_SCREWS, ORDER[::-1], "lid screws out"))
        if PARKS:
            self.go_on("lid off", self.lid_off)
            for n in HEADERS:
                self.go_on(f"unplug {n}", lambda n=n: self.unplug(n, fact("plug", "foot") and self.fault != "no foot"))
        else:
            if not self.stuck and not self.lid_off():      # as drawn, the wire holds the lid. A person cuts it, and the work goes on
                self.m.tendon_range[0, 1] = 3.0
                self.leave("bond wire off the lid")
            self.go_on("lid off, wire cut by hand", lambda: self.lid_off("lid off, wire cut by hand"))
            self.leave("leads out of the board's terminals")
            self.go_on("board screws out", lambda: self.screws_out(BOARD_SCREWS, range(6), "board screws out"))
        self.go_on("board out", self.board_out)
        self.leave("pads and transformers off the board", "connectors, cord and earth out of the box")

    def unit(self, tack=None):
        """The build, and then the teardown."""
        t = time.time()
        self.build()
        self.takedown(tack)
        return self.report(t)

    def report(self, t):
        return {"rev": REV, "arm": self.arm, "sense": self.sense, "fault": self.fault, "shift_mm": [round(float(a) / MM, 4) for a in self.shift[:2]], "turn_deg": round(math.degrees(self.turn), 4),
                "build": self.built_steps, "built": self.built, "teardown": self.steps, "teardown_s": round(self.d.time - self.t1, 1), "tack_pa": self.tack,
                "peak_torque_share": [round(float(a), 3) for a in self.peak], "off_plan_mm": round(self.lost / MM, 3), "deepest_mm": round(self.deep / MM, 3), "log": self.log, "wall_s": round(time.time() - t, 1)}

    def turn_screw(self, i, kind=run.LID_SCREWS):
        return super().turn_screw(i, kind)


# ---------------------------------------------------------------- where the arm stands

def legs():
    """The ends of every straight move that the plan makes with no error: (site, place)."""
    top = np.array([0, 0, LID_TOP])
    home = GRIP - MID
    out = [("cup2", BOARD_AT + home + [0, 0, 0.05]), ("cup2", BOARD_AT + home), ("cup2", BOARD_AT + home + [0, 0, CLEAR]), ("cup2", NEST + GRIP + [0, 0, 0.1]), ("cup2", NEST + GRIP), ("cup2", NEST + GRIP + [0, 0, 0.08])]
    for n in HEADERS:
        z1 = plug_shape(n)[1][4]
        park = NEST + np.array([PARKS[n][0], PARKS[n][1], PARKS[n][2] + z1])
        h = NEST + header(n)[0] + [0, 0, 0.004 + z1]
        out += [("drv", park + [0, 0, 0.05]), ("drv", park), ("drv", h + [0, 0, 0.015]), ("drv", h), ("drv", h + [0, 0, 0.06])]
    for kind in [BOARD_SCREWS] * (not PARKS) + [run.LID_SCREWS]:
        for i in range(len(kind.holes)):
            s = kind.at(i) + [0, 0, kind.size["head_h"]]
            h = NEST + np.array([kind.holes[i][0], kind.holes[i][1], kind.top + kind.size["head_h"]])
            out += [("drv", s + [0, 0, 0.04]), ("drv", s), ("drv", s + [0, 0, 0.04]), ("drv", h + [0, 0, 0.04]), ("drv", h), ("drv", h + [0, 0, 0.04])]
    out += [("vac", TRAY + MIDDLE + top + [0, 0, 0.05]), ("vac", TRAY + MIDDLE + top), ("vac", TRAY + MIDDLE + top + [0, 0, CLEAR]), ("vac", NEST + MIDDLE + top + [0, 0, CLEAR]), ("vac", NEST + MIDDLE + top), ("vac", NEST + MIDDLE + top + [0, 0, 0.06])]
    ex, _, uy = fact("touch", "at")
    for p in ([ex, -0.008, 0.0472], [LONG - ex, -0.008, 0.0472], [-0.008, uy, 0.0472]):
        out += [("drv", NEST + p + [0, 0, 0.09]), ("drv", NEST + p)]
    return out


SAFE = fact("layout", "safe")


def over(at, p):
    """The straight moves from one place to another: up, across above the posts, and down."""
    enough = SAFE - 0.001
    if np.hypot(*(p - at)[:2]) < 0.03 or min(at[2], p[2]) >= enough:
        return [p]
    legs = [] if at[2] >= enough else [np.array([at[0], at[1], SAFE])]
    high = max(at[2], SAFE)
    return legs + ([p] if p[2] >= enough else [np.array([p[0], p[1], high]), p])


def follow(r, yaw, q, todo, height=None):
    """How many legs the arm follows in small straight steps, the joint room left on the way, and its lowest joint. Another
    robot has its own way to say how low it hangs (`height`)."""
    joints = [r.m.jnt_bodyid[r.m.joint(j).id] for j in r.joints[2:]]
    site, at, room, low = todo[0][0], todo[0][1], 9.0, 9.0
    for done, (to, p) in enumerate(todo):
        ways = []
        if to != site and at[2] < SAFE - 0.001:                    # up before the tool is changed
            ways.append((site, np.array([at[0], at[1], SAFE])))
        ways.append((to, p))
        for t, w in ways:
            if t != site:
                r.d.qpos[r.adr] = q
                mujoco.mj_kinematics(r.m, r.d)
                site, at = t, r.d.site_xpos[r.m.site(t).id].copy()
            for goal in over(at, w):
                n = max(1, int(np.linalg.norm(goal - at) / 0.006))
                for k in range(n):
                    q, far, lean = r.solve(site, at + (goal - at) * (k + 1) / n, yaw if site == "drv" else 0.0, q, 3, 0.002)
                    room = min(room, float(np.min(np.minimum(q - r.lo, r.hi - q))))
                    low = min(low, height(r) if height else float(min(r.d.xpos[b][2] for b in joints)))
                if far > 2e-4 or lean > 2e-3 or low < 0.06:
                    return done, room, low
                at = goal
    return len(todo), room, low


def look(job):
    """One place for the foot and one turn of the tool: the best posture found there."""
    arm, foot, yaw, first, tries = job
    rng, todo, best = np.random.default_rng(7), legs(), None
    r = run.Reach(model(arm, foot, (0, 0), 0.0, None, yaw), arm)          # the heads are mounted with the same turn
    for k in range(tries):
        start = np.array(first) if k == 0 and first else r.rest if k < 2 else np.clip(r.rest + rng.normal(0, 0.6, r.n), r.lo, r.hi)
        q, far, lean = r.solve(todo[0][0], todo[0][1], 0.0, start, 80, 0.02)
        if far > 2e-4 or lean > 2e-3:
            continue
        done, room, low = follow(r, yaw, q, todo)
        if best is None or (done, room) > (best["legs_followed"], best["room_on_the_way_rad"]):
            # where the trial itself starts from: the lid's head over the lid's tray, as run.py has it
            s, far2, lean2 = r.solve("vac", TRAY + MIDDLE + [0, 0, LID_TOP + 0.05], 0.0, q, 120, 0.002)
            if far2 < 2e-4 and lean2 < 2e-3:
                best = {"arm": arm, "rev": REV, "foot": list(foot), "tool_turn": yaw, "legs": len(todo), "legs_followed": done, "room_on_the_way_rad": round(room, 3), "lowest_joint_m": round(low, 3), "start": [float(a) for a in s]}
        if best and best["legs_followed"] == len(todo) and best["room_on_the_way_rad"] > 0.1:
            break
    return best


def place(out, arm, jobs=4, tries=5):
    """Looks for a foot, a turn of the tool and a posture from which the arm follows every leg. It looks first where the
    first round's arm stood."""
    old = run.load(f"results/cell/reach-{arm}.json")
    ups = (0.0,) if arm in ("ur5e", "fr3") else (0.2, 0.1, 0.0)
    feet = [tuple(old["foot"])] + [(x, y, z) for z in ups for x in ((0.0, 0.08, 0.16, -0.1) if arm in ("ur5e", "fr3") else (0.16, 0.22, 0.08)) for y in (0.0, 0.05, -0.08)]
    turns = [old["tool_turn"]] + [a for a in (0.0, math.pi / 2, -math.pi / 2, math.pi) if abs(a - old["tool_turn"]) > 0.01]
    todo = [(arm, f, a, old["start"], tries) for f in dict.fromkeys(feet) for a in turns]
    best, looked = None, 0
    with Pool(jobs) as pool:
        for got in pool.imap(look, todo, chunksize=1):
            looked += 1
            if got and (best is None or (got["legs_followed"], got["room_on_the_way_rad"]) > (best["legs_followed"], best["room_on_the_way_rad"])):
                best = got
                write(os.path.join(out, f"place-{REV}-{arm}.json"), best)
                print(looked, "of", len(todo), json.dumps({k: best[k] for k in best if k != "start"}), flush=True)
            if best and best["legs_followed"] == best["legs"] and best["room_on_the_way_rad"] > 0.1:
                pool.terminate()
                break
    print("looked at", looked, "of", len(todo), "places", flush=True)


# ---------------------------------------------------------------- many trials

def draw(mm, seed):
    rng = np.random.default_rng([seed, 11])
    a = rng.uniform(0, 2 * math.pi)
    return (mm * MM * math.cos(a), mm * MM * math.sin(a)), math.radians(run.fact("error", "turn")) * mm * rng.uniform(-1, 1)


def one(job):
    out, arm, sense, mm, seed, fault, film, tack = job
    where = json.load(open(os.path.join(out, f"place-{REV}-{arm}.json")))
    shift, turn = draw(mm, seed)
    try:
        t = Build(arm, where, sense, shift, turn, seed, fault, film)
        row = t.unit(tack)
    except Exception as e:
        import traceback
        row = {"rev": REV, "arm": arm, "sense": sense, "fault": fault, "broke": f"{type(e).__name__}: {e}", "at": traceback.format_exc()[-600:]}
        t = None
    row.update({"mm": mm, "seed": seed})
    return (row, t) if film else row


def short(row):
    if "broke" in row:
        return row["broke"] + "\n" + row.get("at", "")
    f = lambda rows: " | ".join(f"{s['step']}: {s['did'] or '?'} {s['why']} {s['seconds']}s" for s in rows)
    return f"{row['rev']} {row['arm']} {row['sense']} {row['mm']} mm seed {row['seed']} [{row['wall_s']} s]\n  build    {f(row['build'])}\n  teardown {f(row['teardown'])}"


FAULTS = {"no vacuum": "the cups have no vacuum", "weak push": "the gripper pushes with 12 N, less than the contacts need",
          "fat screw": "the lid's screws are a quarter too thick", "no foot": "nothing holds the header down while the plug is pulled"}


def many(out, arms, senses, mms, n, jobs, tag="", faults=(None,)):
    todo = [(out, a, s, mm, k, f, None, None) for f in faults for a in arms for s in senses for mm in mms for k in range(n if mm > 0 or s == "touch" else 1)]
    t, rows = time.time(), []
    name = f"build-{REV}-{'+'.join(arms)}-{'+'.join(senses)}{tag}.json"
    with Pool(jobs) as pool, open(os.path.join(out, name + "l"), "w") as f:      # each row as it comes, in case the run is stopped
        for row in pool.imap_unordered(one, todo, chunksize=1):
            rows.append(row)
            f.write(json.dumps(row) + "\n")
            f.flush()
    rows.sort(key=lambda r: (r["arm"], r["sense"], r["mm"], r["seed"], r.get("fault") or ""))
    write(os.path.join(out, name), {"about": "Raw end states from cell/build.py. Nothing here is judged.", "mujoco": mujoco.__version__, "time_step_s": DT, "rows": rows})
    print(name, len(rows), "trials", round(time.time() - t, 1), "s", flush=True)


if __name__ == "__main__":
    what, a = sys.argv[2], sys.argv[3:]
    if what == "place":
        place(a[0], a[1])
    elif what == "run":
        many(a[0], a[1].split(","), a[2].split(","), [float(x) for x in a[3].split(",")], int(a[4]), int(a[5]) if len(a) > 5 else 4)
    elif what == "canary":                       # with no error in place, so that only the fault can stop it
        many(a[0], ["ur5e"], ["blind"], [0.0], 1, 4, "-faults", [f for f in FAULTS if PARKS or f != "no foot" and f != "weak push"])
    elif what == "try":
        row = one((a[0], a[1], a[2], float(a[3]), int(a[4]), a[5] if len(a) > 5 and a[5] else None, None, None))
        print(short(row))
        print(json.dumps(row)[:int(a[6]) if len(a) > 6 else 0])
