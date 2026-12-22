"""Runs the assembly cell's trials in MuJoCo and writes what happened, without judging it.

Why this file is Python: MuJoCo is a C library, and Rattle can neither start a program nor link one whose calls it can
check. So this file only builds the scene from the fact files, steps it and writes the raw end state. The crate cell/
(Rattle) reads that and judges it.

What is computed and what is a formula:
- by contact: the lid's holes, underside, edges and pedestals; the screws' tips and heads; the nuts' mouths; the hard
  stop; the pins or posts; the arm's joints with their torque limits.
- by formula: the vacuum cups (springs that let go past their hold), the gasket (pressure by squeeze, friction), and a
  screw in its thread (it moves 0.7 mm a turn along the nut's axis; the torque is K d F of the force that this takes).
- declared: the change of tool, the screw's place in its stand, and that the arm's own links touch nothing.

The robot follows a written plan. It isn't a learned policy. It doesn't know the error that a trial plants.

  run.py reach ARM OUT                 finds where the arm can stand, and whether it reaches every pose
  run.py trials OUT ARM[,ARM] WAY[,WAY] MM[,MM] N [full|lid] [JOBS]
  run.py canaries OUT                  faults that the scene must refuse

show.py draws the trials.
"""
import json, math, os, sys, time, hashlib
from multiprocessing import Pool
import numpy as np
import mujoco

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def load(path):
    with open(os.path.join(ROOT, path)) as f:
        return json.load(f)


CELL = load("worlds/cell.json")
ROBOTS = load("worlds/robots.json")
SOLIDS = load(os.environ.get("CELL_SOLIDS", "results/micro-inverter/product/cell-solids.json"))


BENCH = json.loads(os.environ.get("CELL_BENCH") or "{}")      # where another robot's bench has things (cell/hands.py)


def fact(group, name):
    if group == "layout" and name in BENCH:
        return BENCH[name]
    row = CELL[group][name]
    return row["value"] if "value" in row else row["values"]


MM = 1e-3
DT = float(os.environ.get("CELL_DT", 0)) or fact("contact", "step")
ROUNDS = round(0.004 / DT)            # steps of the world in one tick of the plan, 4 ms
NEST = np.array(fact("layout", "nest"))
TRAY = np.array(fact("layout", "lid_tray"))
STAND = np.array(fact("layout", "screw_stand"))
CLEAR = fact("layout", "clear")
LONG, WIDE = SOLIDS["lid"]["prisms"][0]["x"][1] * MM, SOLIDS["lid"]["prisms"][0]["y"][1] * MM
RIM, LID_IN = SOLIDS["rim"] * MM, SOLIDS["lid_in"] * MM
LID_TOP = SOLIDS["lid"]["prisms"][0]["z"][1] * MM
PLATE = LID_TOP - LID_IN
HOLES = [((p["x"][0] + p["x"][1]) / 2 * MM, p["y"][0] * MM, (p["x"][1] - p["x"][0]) / 2 * MM)
         for p in SOLIDS["lid"]["prisms"] if p["what"] == "a lid screw's hole"]
NUTS = [((p["x"][0] + p["x"][1]) / 2 * MM, p["y"][0] * MM, (p["x"][1] - p["x"][0]) / 2 * MM)
        for p in SOLIDS["base"]["prisms"] if p["what"] == "a rim nut's hole"]
PEDESTALS = [p for p in SOLIDS["lid"]["prisms"] if p["what"] == "a pedestal"]
WALL_OUT = [SOLIDS["base"]["prisms"][0][k] for k in ("x", "y")]
STOP_IN = [SOLIDS["base"]["prisms"][3][k] for k in ("x", "y")]
MIDDLE = np.array([LONG / 2, WIDE / 2, 0.0])
ORDER = [1, 4, 6, 7, 0, 5, 2, 3]      # across the lid, so that it comes down level
PIPE = fact("contact", "lid_kg_m3")
SCREW = {k: CELL["screw"][k]["value"] for k in CELL["screw"]}
NOSE = 0.12                            # how far the screwdriver's nose stands out from the arm's flange, m


def posts():
    """The nest's eight posts: midway between the screws along each long side, and either side of the screw at each end, far
    enough from it for the screwdriver's can. In the first round the end posts stood 11 mm and 39 mm from that screw's line,
    and the can went 1 to 7 mm into the nearer one; cell/clash.py found it."""
    row = sorted(x for x, y, _ in HOLES if y < WIDE / 2 and 0.02 < x < LONG - 0.02)
    mid = [(a + b) / 2 for a, b in zip(row, row[1:])]
    end = [y for x, y, _ in HOLES if x < 0.02][0]
    off = fact("locating", "nest_end")
    return ([(x, 0, -90) for x in mid] + [(x, WIDE, 90) for x in mid]
            + [(0, end + s * off, 180) for s in (-1, 1)] + [(LONG, end + s * off, 0) for s in (-1, 1)])


class Fastener:
    """One kind of screw, with where it goes and how it is driven."""

    def __init__(self, name, holes, nuts, size, stand, top, push, torque, factor, wide, speed):
        self.name, self.holes, self.nuts, self.size, self.stand, self.top = name, holes, nuts, size, stand, top
        self.push, self.torque, self.factor, self.wide, self.speed = push, torque, factor, wide, speed

    def at(self, i):
        """Where the underside of its head waits in the stand."""
        return self.stand + np.array([0.015 * i, 0, self.size["long"] + 0.01])


LID_SCREWS = Fastener("screw", HOLES, NUTS, SCREW, STAND, LID_TOP, fact("driver", "push"), fact("driver", "torque"), fact("driver", "nut_factor"), 0.004, fact("driver", "speed"))


# ---------------------------------------------------------------- the scene

def nums(xs):
    return " ".join(f"{x:.7g}" for x in xs)


def box(name, x, y, z, extra):
    """A box by its extents, in metres."""
    c = [(a[0] + a[1]) / 2 for a in (x, y, z)]
    h = [(a[1] - a[0]) / 2 for a in (x, y, z)]
    return f'<geom {f"""name="{name}" """ if name else ""}type="box" pos="{nums(c)}" size="{nums(h)}" {extra}/>'


def ring(at, r, out, z, extra, n=16):
    """A round hole of radius r, as n flat boxes from r to out, between the heights z."""
    rows = []
    half = out * math.tan(math.pi / n)
    for k in range(n):
        a = 2 * math.pi * (k + 0.5) / n
        mid = (r + out) / 2
        pos = [at[0] + mid * math.cos(a), at[1] + mid * math.sin(a), (z[0] + z[1]) / 2]
        rows.append(f'<geom type="box" pos="{nums(pos)}" size="{nums([(out - r) / 2, half, (z[1] - z[0]) / 2])}" '
                    f'euler="0 0 {math.degrees(a):.6g}" {extra}/>')
    return "\n".join(rows)


def turned(profile, n=24):
    """The corners of a solid of revolution whose half outline is a list of (radius, height)."""
    return " ".join(nums([r * math.cos(2 * math.pi * k / n), r * math.sin(2 * math.pi * k / n), h])
                    for r, h in profile for k in range(n))


# Who may touch whom: 1 lid's underside and the stop, 2 screws and holes, 4 pedestals and parts, 8 lid's edges and posts,
# 16 the lid's two locating holes and the pins, 32 the screws' heads and the lid
def touch(kind, moving):
    return f'contype="{kind if moving else 0}" conaffinity="{0 if moving else kind}"'


SEEN = 'contype="0" conaffinity="0"'


TOOLS = ""                             # more tools on the flange, for cell/build.py


def heads(yaw, turn=None):
    """The lid's vacuum head and the screwdriver with its sprung nose, as they hang from a flange."""
    cups = "".join(f'<geom type="cylinder" fromto="{c[0]} {-c[1]} 0.06 {c[0]} {-c[1]} 0.075" size="0.018" {SEEN} material="rubber" mass="0"/>'
                   for c in fact("vacuum", "cups"))
    nose = (f'<body name="nose" pos="0 0 {NOSE}" gravcomp="1"><inertial pos="0 0 0" mass="0.06" diaginertia="1e-5 1e-5 1e-5"/>'
            f'<joint name="nx" type="slide" axis="1 0 0" stiffness="{fact("driver", "nose_stiff")[0]}" damping="12"/>'
            f'<joint name="ny" type="slide" axis="0 1 0" stiffness="{fact("driver", "nose_stiff")[0]}" damping="12"/>'
            f'<joint name="nz" type="slide" axis="0 0 1" stiffness="{fact("driver", "nose_stiff")[1]}" damping="12"/>'
            f'<joint name="nrx" axis="1 0 0" stiffness="{fact("driver", "nose_turn")}" damping="0.006"/>'
            f'<joint name="nry" axis="0 1 0" stiffness="{fact("driver", "nose_turn")}" damping="0.006"/>'
            f'<geom name="bit" type="cylinder" fromto="0 0 -0.05 0 0 0" size="0.004" {SEEN} material="tool" mass="0"/>'
            f'<site name="nose" pos="0 0 0" size="0.001"/></body>')
    vac = (f'<body name="vac" euler="0 0 {math.degrees(yaw):.8g}" gravcomp="1"><inertial pos="0 0 0.05" mass="{fact("vacuum", "tool_mass")}" diaginertia="0.002 0.004 0.005"/>'
           f'<geom name="vac_plate" type="box" pos="0 0 0.055" size="0.12 0.065 0.005" {SEEN} material="tool" mass="0"/>'
           f'<geom name="vac_post" type="cylinder" fromto="0 0 0 0 0 0.05" size="0.02" {SEEN} material="tool" mass="0"/>{cups}'
           f'<site name="vac" pos="0 0 0.075" size="0.001"/></body>')
    drv = (f'<body name="drv" {"" if turn is None else f"""euler="0 0 {math.degrees(turn):.8g}" """}gravcomp="1"><inertial pos="0 0 0.05" mass="{fact("driver", "tool_mass")}" diaginertia="0.002 0.002 0.001"/>'
           f'<geom name="drv_can" type="cylinder" fromto="0 0 0 0 0 {NOSE - 0.04}" size="0.022" {SEEN} material="tool" mass="0"/>'
           f'<site name="drv" pos="0 0 {NOSE}" size="0.001"/>{nose}</body>')
    return vac, drv


def arm_xml(arm, base, yaw=0.0):
    chain = ROBOTS["chains"][arm]
    out, acts = [], []
    links = chain["links"]
    thick = {"ur5e": 0.05, "fr3": 0.05, "yam": 0.03, "so101": 0.018}[arm]
    for i, l in enumerate(links):
        nxt = links[i + 1]["pos"] if i + 1 < len(links) else chain["tool"]["pos"]
        d = np.linalg.norm(nxt)
        if d > 0.02:
            shape = f'<geom type="capsule" fromto="0 0 0 {nums(nxt)}" size="{thick * (1 - 0.06 * i):.4g}" {SEEN} material="arm" mass="0"/>'
        else:
            shape = f'<geom type="sphere" size="{thick * (1 - 0.06 * i):.4g}" {SEEN} material="arm" mass="0"/>'
        out.append(
            f'<body name="link{i}" pos="{nums(l["pos"])}" quat="{nums(l["quat"])}" gravcomp="1">'
            f'<inertial pos="{nums(l["com"])}" mass="{l["mass"]}" diaginertia="{nums(l["inertia"])}"/>'
            f'<joint name="j{i}" axis="0 0 1" range="{nums([math.degrees(a) for a in l["range"]])}" armature="{l["armature"]}" damping="{l["damping"]}" '
            f'frictionloss="{l["friction"]}" actuatorgravcomp="true" actuatorfrcrange="{-l["torque"]} {l["torque"]}"/>{shape}')
        acts.append(f'<position name="a{i}" joint="j{i}" kp="{l["kp"]}" kv="{l["kv"]}" forcerange="{-l["torque"]} {l["torque"]}"/>')
    t = chain["tool"]
    vac, drv = heads(yaw)
    out.append(
        f'<body name="flange" pos="{nums(t["pos"])}" quat="{nums(t["quat"])}" gravcomp="1">'
        f'<inertial pos="0 0 0.03" mass="1e-4" diaginertia="1e-7 1e-7 1e-7"/><site name="flange" size="0.001"/>{vac}{drv}{TOOLS}</body>')
    return (f'<body name="stand" pos="{nums(base)}"><geom type="cylinder" fromto="0 0 -0.03 0 0 0.02" size="0.07" {SEEN} material="arm"/>'
            + "\n".join(out) + "</body>" * len(links) + "</body>", "\n".join(acts))


def lid_mass():
    return SOLIDS["lid"]["mm3"] * 1e-9 * PIPE


def scene(arm, base, way, shift, turn, fault=None, yaw=0.0, more=None):
    """The whole scene. `shift` (m) and `turn` (rad) are where the base really stands, which the plan does not know.
    `yaw` is how the vacuum head is bolted to the flange, so that its long side lies along the lid. `more` is what
    cell/build.py adds: a board that moves, wires, plugs and what holds them."""
    more = more or {}
    lid = lambda p, z: ([p["x"][0] * MM - LONG / 2, p["x"][1] * MM - LONG / 2],
                        [p["y"][0] * MM - WIDE / 2, p["y"][1] * MM - WIDE / 2],
                        [p["z"][0] * MM - LID_TOP, p["z"][1] * MM - LID_TOP])
    L = []        # the lid, about the middle of its outer face
    skin = 'material="lid" mass="0" ' + SEEN
    L.append(box("lid_plate", [-LONG / 2, LONG / 2], [-WIDE / 2, WIDE / 2], [-PLATE, 0], skin))
    band = 0.0104                       # the plate's edge, as wide as the hard stop under it
    for x, y in (([-LONG / 2, LONG / 2], [-WIDE / 2, -WIDE / 2 + band]), ([-LONG / 2, LONG / 2], [WIDE / 2 - band, WIDE / 2]),
                 ([-LONG / 2, -LONG / 2 + band], [-WIDE / 2 + band, WIDE / 2 - band]), ([LONG / 2 - band, LONG / 2], [-WIDE / 2 + band, WIDE / 2 - band])):
        L.append(box(None, x, y, [-PLATE, 0], f'contype="9" conaffinity="0" group="3" mass="0"'))
    for x, y, r in HOLES:
        L.append(ring((x - LONG / 2, y - WIDE / 2), r, 0.0069, [-PLATE, 0], touch(2, False) + ' group="3" mass="0"'))
        for ux, uy in ((1, 0), (-1, 0), (0, 1), (0, -1)):      # four pads under the head, which is all that the head may touch
            hx, hy = (0.0005, 0.0008) if ux else (0.0008, 0.0005)
            L.append(f'<geom type="box" pos="{nums([x - LONG / 2 + 0.003 * ux, y - WIDE / 2 + 0.003 * uy, -PLATE / 2])}" size="{hx} {hy} {PLATE / 2}" {touch(32, False)} group="3" mass="0"/>')
    for k, p in enumerate(PEDESTALS):
        x, y, z = lid(p, 0)
        L.append(box(f"pedestal{k}", x, y, z, f'{touch(4, True)} material="lid" mass="0"'))
    B = []        # the base, in the shop's frame
    wx, wy = [[a * MM for a in w] for w in WALL_OUT]
    sx, sy = [[a * MM for a in w] for w in STOP_IN]
    t = SOLIDS["wall"] * MM
    skin = 'material="base" ' + SEEN
    B.append(box("floor", wx, wy, [0, 0.003], skin))
    for x, y in ((wx, [wy[0], wy[0] + t]), (wx, [wy[1] - t, wy[1]]), ([wx[0], wx[0] + t], wy), ([wx[1] - t, wx[1]], wy)):
        B.append(box(None, x, y, [0, RIM], skin))
    for x, y in (([0, LONG], [0, wy[0]]), ([0, LONG], [wy[1], WIDE]), ([0, wx[0]], wy), ([wx[1], LONG], wy)):
        B.append(box(None, x, y, [0.045, RIM], skin))
    for x, y in (([0, LONG], [0, sy[0]]), ([0, LONG], [sy[1], WIDE]), ([0, sx[0]], sy), ([sx[1], LONG], sy)):
        B.append(box(None, x, y, [RIM - 0.001, LID_IN], f'{touch(1, False)} material="base"'))
    for x, y, r in NUTS:
        B.append(ring((x, y), SCREW["nut_mouth_r"], 0.0065, [SCREW["nut_top"] - 0.003, SCREW["nut_top"]], touch(2, False) + ' group="3"'))
        B.append(ring((x, y), r, 0.0069, [SCREW["nut_top"], LID_IN], touch(2, False) + ' group="3"'))
        B.append(f'<geom type="cylinder" pos="{x} {y} {LID_IN + 0.0001}" size="{r} 0.0001" rgba="0.1 0.1 0.1 1" {SEEN}/>')
    bx, by, bz = SOLIDS["board"]["at"]
    ex, ey, ez = SOLIDS["board"]["size"]
    if not more:
        B.append(box("board", [bx * MM, (bx + ex) * MM], [by * MM, (by + ey) * MM], [bz * MM, (bz + ez) * MM], 'material="board" ' + SEEN))
    for p in [] if more else SOLIDS["parts"]:
        if p["z"][1] - p["z"][0] > 1.0:
            B.append(box("part_" + p["part"], *[[a * MM for a in p[k]] for k in "xyz"], f'{touch(4, False)} material="part"'))
    if way == "nest":
        gap, (lead, up, tall) = fact("locating", "nest_gap"), fact("locating", "nest_lead")
        slope, slant = math.degrees(math.atan2(lead, up)), math.hypot(lead, up)
        face = f'{touch(8, False)} material="post"'
        for u, v, a in posts():
            B.append(f'<body pos="{u} {v} {LID_TOP}" euler="0 0 {a}">'
                     f'<geom type="box" pos="{gap + 0.004} 0 {(tall - 0.02) / 2}" size="0.004 0.008 {(tall + 0.02) / 2}" {face}/>'
                     f'<body pos="{gap} 0 {tall}" euler="0 {slope:.5g} 0"><geom type="box" pos="0.004 0 {slant / 2:.6g}" size="0.004 0.008 {slant / 2:.6g}" {face}/></body></body>')
    if way == "pins":
        r, gap = fact("locating", "pin_r"), fact("locating", "pin_gap")
        (px, py), (qx, qy) = fact("locating", "pins_at")
        for x, y in ((px, py), (qx, qy)):
            B.append(f'<geom type="mesh" mesh="pin" pos="{x} {y} {LID_IN}" {touch(16, False)} material="post"/>')
        L.append(ring((px - LONG / 2, py - WIDE / 2), r + gap, 0.0042, [-PLATE, 0], touch(16, True) + ' group="3" mass="0"'))
        a = math.degrees(math.atan2(qy - py, qx - px))
        L.append(f'<body pos="{qx - LONG / 2} {qy - WIDE / 2} {-PLATE / 2}" euler="0 0 {a:.6g}">'
                 + "".join(f'<geom type="box" pos="0 {s * (r + gap + 0.001)} 0" size="0.004 0.001 {PLATE / 2}" {touch(16, True)} group="3" mass="0"/>' for s in (-1, 1)) + "</body>")
    L += more.get("lid", [])
    B += more.get("base", [])
    S = []        # the screws, about the underside of the head
    k = 1.25 if fault == "fat screw" else 1.0
    for i in range(8):
        at = STAND + np.array([0.015 * i, 0, SCREW["long"] + 0.01])
        S.append(f'<body name="screw{i}" pos="{nums(at)}" gravcomp="1"><freejoint name="s{i}"/>'
                 f'<inertial pos="0 0 -0.002" mass="{SCREW["moving"]}" diaginertia="4e-5 4e-5 2e-5"/>'
                 f'<geom name="shank{i}" type="mesh" mesh="shank" {touch(2, True)} material="steel"/>'
                 f'<geom name="head{i}" type="cylinder" fromto="0 0 0 0 0 {SCREW["head_h"]}" size="{SCREW["head_r"]}" {touch(32, True)} material="steel"/></body>')
    robot, acts = arm_xml(arm, base, yaw)
    m = lid_mass()
    turn_about = lambda v: np.array([math.cos(turn) * v[0] - math.sin(turn) * v[1], math.sin(turn) * v[0] + math.cos(turn) * v[1], 0])
    at = NEST + MIDDLE + np.array([shift[0], shift[1], 0]) - turn_about(MIDDLE)
    prof = [(SCREW["tip_r"] * k, -SCREW["long"]), (SCREW["shank_r"] * k, -SCREW["long"] + SCREW["tip_h"]), (SCREW["shank_r"] * k, 0)]
    up = fact("locating", "pin_up")
    pin = [(fact("locating", "pin_r"), -0.001), (fact("locating", "pin_r"), up[0]), (fact("locating", "pin_tip_r"), up[0] + up[1])]
    ix, iy, iz = m / 12 * (WIDE ** 2 + 0.01 ** 2), m / 12 * (LONG ** 2 + 0.01 ** 2), m / 12 * (LONG ** 2 + WIDE ** 2)
    return f"""<mujoco model="assembly cell">
<option timestep="{DT}" integrator="implicitfast" cone="elliptic" impratio="5" gravity="0 0 -9.81"/>
<size memory="64M"/><compiler angle="degree" autolimits="true"/>
<visual><global offwidth="1600" offheight="1000"/><quality shadowsize="4096"/><headlight ambient="0.45 0.45 0.45" diffuse="0.45 0.45 0.45" specular="0.1 0.1 0.1"/></visual>
<default><geom solref="{2 * DT} 1" solimp="0.99 0.999 0.0001" friction="{fact("contact", "friction")} 0.005 0.0001" condim="3"/>
<equality solref="{2 * DT} 1" solimp="0.99 0.999 0.0001"/></default>
<asset>
<mesh name="shank" vertex="{turned(prof)}"/><mesh name="pin" vertex="{turned(pin)}"/>{chr(10).join(more.get("asset", []))}
<material name="lid" rgba="0.36 0.40 0.45 1"/><material name="base" rgba="0.24 0.27 0.31 1"/><material name="board" rgba="0.10 0.42 0.28 1"/>
<material name="part" rgba="0.72 0.72 0.70 1"/><material name="steel" rgba="0.85 0.86 0.88 1" specular="0.8"/><material name="post" rgba="0.93 0.62 0.12 1"/>
<material name="arm" rgba="0.80 0.83 0.86 1"/><material name="tool" rgba="0.30 0.45 0.62 1"/><material name="rubber" rgba="0.12 0.12 0.13 1"/>
<material name="bench" rgba="0.95 0.95 0.93 1"/></asset>
<worldbody>
<light pos="0.2 -0.6 1.6" dir="0.1 0.4 -1" castshadow="true" diffuse="0.5 0.5 0.5"/>
<geom type="box" pos="0.35 0 -0.035" size="0.75 0.6 0.005" material="bench" {SEEN}/>
<body name="base" pos="{nums(at)}" euler="0 0 {math.degrees(turn):.8g}">{chr(10).join(B)}</body>
<body name="lid" pos="{nums(TRAY + MIDDLE + [0, 0, LID_TOP])}"><freejoint name="lid"/><inertial pos="0 0 -0.004" mass="{m}" diaginertia="{ix} {iy} {iz}"/>{chr(10).join(L)}</body>
<geom type="box" pos="{nums(STAND + [0.0525, 0, 0.004])}" size="0.065 0.012 0.004" material="post" {SEEN}/>
{chr(10).join(S)}
{chr(10).join(more.get("world", []))}
{robot}
</worldbody>
<equality>{"".join(f'<weld name="hold{i}" body1="screw{i}" body2="world"/><weld name="grip{i}" body1="screw{i}" body2="nose" active="false"/>' for i in range(8))}
<weld name="tray" body1="lid" body2="world"/>{chr(10).join(more.get("equality", []))}</equality>{more.get("tendon", "")}
<actuator>{acts}</actuator></mujoco>"""


# ---------------------------------------------------------------- the arm's plan: a pose of the tool to joint angles

DOWN = np.diag([1.0, -1.0, -1.0])


def rotz(a):
    return np.array([[math.cos(a), -math.sin(a), 0], [math.sin(a), math.cos(a), 0], [0, 0, 1.0]])


class Reach:
    """Joint angles for a pose of a tool's site, on the arm as the plan believes it to be."""

    def __init__(self, m, arm):
        self.m, self.d = m, mujoco.MjData(m)
        chain = ROBOTS["chains"][arm] if isinstance(arm, str) else arm      # a hand of cell/hands.py brings its own chain
        self.n = len(chain["links"])
        self.joints = [f"{chain.get('side', '')}j{i}" for i in range(self.n)]
        self.adr = [m.joint(j).qposadr[0] for j in self.joints]
        self.dof = [m.joint(j).dofadr[0] for j in self.joints]
        self.lo = np.array([l["range"][0] for l in chain["links"]])
        self.hi = np.array([l["range"][1] for l in chain["links"]])
        self.rest = np.array(chain["start"], float)
        self.jp, self.jr = np.zeros((3, m.nv)), np.zeros((3, m.nv))
        self.tip = np.eye(3)            # how far the tool is tipped out of the vertical
        self.lean = None                # how far the robot itself holds it askew, which the plan does not know

    def solve(self, site, pos, yaw, q, rounds=3, pull=0.0):
        """From q towards the pose: the new angles, and the distance (m) and angle (rad) that are left."""
        sid = self.m.site(site).id
        want = self.tip @ rotz(yaw) @ DOWN
        if self.lean is not None:
            want = self.lean @ want
        q = q.copy()
        for _ in range(rounds):
            self.d.qpos[self.adr] = q
            mujoco.mj_kinematics(self.m, self.d)
            mujoco.mj_comPos(self.m, self.d)
            e, far, lean = self.error(sid, pos, want)
            mujoco.mj_jacSite(self.m, self.d, self.jp, self.jr, sid)
            J = np.vstack([self.jp[:, self.dof], 0.3 * self.jr[:, self.dof]])
            e = np.concatenate([e[:3], 0.3 * e[3:]])
            A = J @ J.T + 1e-7 * np.eye(6)
            dq = J.T @ np.linalg.solve(A, e)
            if pull:
                back = pull * (self.rest - q)
                dq += back - J.T @ np.linalg.solve(A, J @ back)
            q = np.clip(q + np.clip(dq, -0.3, 0.3), self.lo, self.hi)
        self.d.qpos[self.adr] = q
        mujoco.mj_kinematics(self.m, self.d)
        _, far, lean = self.error(sid, pos, want)
        return q, far, lean

    def error(self, sid, pos, want):
        R = self.d.site_xmat[sid].reshape(3, 3)
        dp = pos - self.d.site_xpos[sid]
        W = want @ R.T
        w = 0.5 * np.array([W[2, 1] - W[1, 2], W[0, 2] - W[2, 0], W[1, 0] - W[0, 1]])
        ang = math.acos(max(-1.0, min(1.0, (np.trace(W) - 1) / 2)))
        if ang > 1e-6 and np.linalg.norm(w) > 1e-9:
            w = w / np.linalg.norm(w) * ang
        return np.concatenate([dp, w]), float(np.linalg.norm(dp)), ang


def poses():
    """Every pose that the plan asks for: (site, place, name)."""
    top = np.array([0, 0, LID_TOP])
    out = [("vac", TRAY + MIDDLE + top, "lid in its tray"), ("vac", TRAY + MIDDLE + top + [0, 0, CLEAR], "above the tray"),
           ("vac", NEST + MIDDLE + top + [0, 0, CLEAR], "above the base"), ("vac", NEST + MIDDLE + top, "lid on the base")]
    for i in range(8):
        s = STAND + np.array([0.015 * i, 0, SCREW["long"] + 0.01 + SCREW["head_h"]])
        out += [("drv", s, f"screw {i + 1} in its stand"), ("drv", s + [0, 0, 0.04], f"above screw {i + 1} in its stand")]
    for i, (x, y, _) in enumerate(HOLES):
        h = NEST + np.array([x, y, LID_TOP + SCREW["head_h"]])
        out += [("drv", h, f"screw {i + 1} home"), ("drv", h + [0, 0, 0.04], f"above hole {i + 1}")]
    return out


def walk(r, yaw, q):
    """The whole plan as the trials run it, in small straight steps from the posture q, with no weight and no contact: how
    many of its legs the arm follows, the joint room that is left, and how low its lowest joint comes. A pose can be in
    reach and still not be reachable from the one before it. The scene has no contact between the arm and the table, so a
    posture with a joint near or under the table is refused here."""
    joints = [r.m.jnt_bodyid[r.m.joint(f"j{i}").id] for i in range(2, r.n)]
    low = 9.0
    top = np.array([0, 0, LID_TOP])
    legs = [("vac", TRAY + MIDDLE + top), ("vac", TRAY + MIDDLE + top + [0, 0, CLEAR]), ("vac", NEST + MIDDLE + top + [0, 0, CLEAR]), ("vac", NEST + MIDDLE + top), ("vac", NEST + MIDDLE + top + [0, 0, 0.05])]
    for i in ORDER:
        s = STAND + np.array([0.015 * i, 0, SCREW["long"] + 0.01 + SCREW["head_h"]])
        h = NEST + np.array([HOLES[i][0], HOLES[i][1], LID_TOP + SCREW["head_h"]])
        legs += [("drv", s + [0, 0, 0.04]), ("drv", s), ("drv", s + [0, 0, 0.04]), ("drv", h + [0, 0, 0.04]), ("drv", h), ("drv", h + [0, 0, 0.04])]
    site, at, room, done = "vac", legs[0][1], 9.0, 0
    for to, p in legs:
        if to != site:
            r.d.qpos[r.adr] = q
            mujoco.mj_kinematics(r.m, r.d)
            site, at = to, r.d.site_xpos[r.m.site(to).id].copy()
        n = max(1, int(np.linalg.norm(p - at) / 0.0024))
        for k in range(n):
            q, far, lean = r.solve(site, at + (p - at) * (k + 1) / n, yaw if site == "drv" else 0.0, q, 2, 0.002)
            room = min(room, float(np.min(np.minimum(q - r.lo, r.hi - q))))
            low = min(low, float(min(r.d.xpos[b][2] for b in joints)))
        if far > 2e-4 or lean > 2e-3 or low < 0.06:
            return done, len(legs), room, low
        at, done = p, done + 1
    return done, len(legs), room, low


def posture(arm, foot, yaw):
    """One posture to start from, found once for the arm and kept: of a dozen tried, the one that follows the whole plan with
    the most joint room."""
    m = mujoco.MjModel.from_xml_string(scene(arm, foot, "none", (0, 0), 0.0, None, yaw))
    r = Reach(m, arm)
    rng = np.random.default_rng(7)
    best = (-1, 0, 0.0, None, 0.0)
    for k in range(12):
        start = r.rest if k == 0 else np.clip(r.rest + rng.normal(0, 0.5, r.n), r.lo, r.hi)
        q, far, lean = r.solve("vac", TRAY + MIDDLE + [0, 0, LID_TOP], 0.0, start, 80, 0.02)
        if far > 2e-4 or lean > 2e-3:
            continue
        done, legs, room, low = walk(r, yaw, q)
        if (done, room) > (best[0], best[2]):
            best = (done, legs, room, q, low)
    return {"legs_followed": best[0], "legs": best[1], "room_on_the_way_rad": round(best[2], 3), "lowest_joint_m": round(best[4], 3), "start": None if best[3] is None else [float(a) for a in best[3]]}


def reach(arm, out):
    """Tries places for the arm's foot and turns of its tool, and keeps the one with the most poses reached."""
    best = None
    rng = np.random.default_rng(7)
    tries = []
    for bx in (0.0, 0.08, 0.16, 0.24, -0.1):
        for by in (0.05, 0.0, 0.12, -0.08):
            tries.append((bx, by, 0.0))
    if arm in ("so101", "yam"):         # the small arms get more places to stand, and a riser
        tries = [(bx, by, bz) for bz in (0.1, 0.2, 0.0) for bx in (0.16, 0.08, 0.24, 0.43) for by in (0.0, 0.05, 0.118)]
    t0 = time.time()
    todo = poses()
    for base in tries:
        m = mujoco.MjModel.from_xml_string(scene(arm, base, "none", (0, 0), 0.0))
        r = Reach(m, arm)
        for yaw in (0.0, math.pi / 2, math.pi, -math.pi / 2):
            got, q, worst, spare = 0, r.rest, "", 9.0
            missed = []
            for k, (site, p, name) in enumerate(todo):
                good = False
                for attempt in range(4 if k == 0 else 2):
                    start = q if attempt == 0 else np.clip(r.rest + rng.normal(0, 0.5, r.n), r.lo, r.hi)
                    qq, far, lean = r.solve(site, p, yaw, start, rounds=60, pull=0.02)
                    if far < 2e-4 and lean < 2e-3:
                        good, q = True, qq
                        break
                if good:
                    got += 1
                    spare = min(spare, float(np.min(np.minimum(q - r.lo, r.hi - q))))
                else:
                    missed.append(name)
            row = {"arm": arm, "foot": list(base), "tool_turn": yaw, "poses": len(todo), "reached": got, "missed": missed[:8], "least_joint_room_rad": round(spare, 3)}
            if best is None or (got, spare) > (best["reached"], best["least_joint_room_rad"]):
                best = row
        if best["reached"] == len(todo) and best["least_joint_room_rad"] > 0.3:
            break
        if time.time() - t0 > 55:
            best["cut_short"] = True
            break
    best.update(posture(arm, best["foot"], best["tool_turn"]))
    write(os.path.join(out, f"reach-{arm}.json"), best)
    print(json.dumps(best), flush=True)
    return best


def write(path, what):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        json.dump(what, f, indent=1)
        f.write("\n")


# ---------------------------------------------------------------- one trial

class Trial:
    @staticmethod
    def made(arm, foot, way, shift, turn, fault, yaw):
        return mujoco.MjModel.from_xml_string(scene(arm, foot, way, shift, turn, fault, yaw))

    def __init__(self, arm, place, way, shift, turn, seed, fault=None, film=None):
        self.arm, self.way, self.fault, self.film = arm, way, fault, film
        self.shift, self.turn = np.array([shift[0], shift[1], 0.0]), turn
        self.m = m = self.made(arm, place["foot"], way, shift, turn, fault, place["tool_turn"])
        self.d = d = mujoco.MjData(m)
        self.astray = np.zeros(3)         # how far the robot really stands from where it believes to stand (cell/hands.py)
        self.r = self.arm_of(m, arm)
        self.act = list(range(self.r.n))
        self.yaw = {"vac": 0.0, "drv": place["tool_turn"]}
        self.slow = np.zeros(self.r.n)
        self.lost = 0.0                 # the furthest that the arm's own joints left it from its plan, m
        self.rng = np.random.default_rng(seed)
        self.n = self.r.n
        self.lid, self.vac, self.drv = m.body("lid").id, m.body("vac").id, m.body("drv").id
        self.flange = m.body("flange").id
        self.cups = None                # each cup's place on the lid, once the vacuum is on
        self.cup_at = np.array([[c[0], c[1], 0.0] for c in fact("vacuum", "cups")])
        self.frames, self.next_frame = [], 0.0
        self.push = np.zeros(3)         # what the tool feels
        self.peak = np.zeros(self.n)    # the largest share of each joint's torque
        self.side = 0.0                 # the largest sideways push of a pedestal on a part, N
        self.side_on = ""
        self.deep = 0.0                 # the deepest that two solids sink into each other, m
        self.log = []
        self.stopped, self.at_stop = None, None
        # the gasket: points along its middle line, in the lid's frame
        x0, x1, y0, y1 = [a * MM for a in (*WALL_OUT[0], *WALL_OUT[1])]
        pts, outw = [], []
        for k in range(16):
            u = (k + 0.5) / 16
            for y, o in ((y0, -1), (y1, 1)):
                pts.append([x0 + u * (x1 - x0), y]); outw.append([0, o])
        for k in range(8):
            u = (k + 0.5) / 8
            for x, o in ((x0, -1), (x1, 1)):
                pts.append([x, y0 + u * (y1 - y0)]); outw.append([o, 0])
        self.foam = np.column_stack([np.array(pts) - [LONG / 2, WIDE / 2], np.full(len(pts), -PLATE)])
        self.foam_out = np.array(outw, float)
        self.foam_len = np.where(self.foam_out[:, 0] == 0, (x1 - x0) / 16, (y1 - y0) / 8)
        self.foam_mid = np.array(pts)
        self.stick = np.full((len(pts), 2), np.nan)
        self.foam_free, self.foam_wide = fact("foam", "free"), fact("foam", "width")
        self.foam_margin, self.foam_slip = fact("foam", "margin"), fact("foam", "slip")
        self.foam_k = (fact("foam", "shear") * self.foam_wide * self.foam_len / 0.0013)[:, None]
        self.base = m.body("base").id
        self.v6 = np.zeros(6)
        side, along = fact("vacuum", "stiff")
        self.cup_k, self.cup_c = np.array([side, side, along]), np.array([20.0, 20.0, 40.0])
        self.hold, self.slip = fact("vacuum", "hold"), fact("vacuum", "slip")
        self.cup_on_tool = m.body("vac").pos + self.cup_at * [1, -1, 1] + [0, 0, 0.075]
        self.hanging = np.array([m.geom(g).name.startswith("pedestal") for g in range(m.ngeom)])
        self.curve = np.array(fact("foam", "pressure"))
        self.limit = m.jnt_actfrcrange[[m.joint(j).id for j in self.r.joints], 1]
        self.stand(place)
        for i in range(8):
            self.pin_to_world(m.equality(f"hold{i}").id, m.body(f"screw{i}").id, m.body(f"screw{i}").pos, [1, 0, 0, 0])
        self.pin_to_world(m.equality("tray").id, self.lid, m.body("lid").pos, [1, 0, 0, 0])
        mujoco.mj_forward(m, d)

    @staticmethod
    def arm_of(m, arm):
        return Reach(m, arm)

    def stand(self, place):
        """The arm where the plan starts: with the lid's cups over the lid's tray."""
        d = self.d
        self.tool_is("vac")
        self.q = np.array(place["start"])     # the posture that the reach check followed the whole plan from
        site, p = "vac", TRAY + MIDDLE + [0, 0, LID_TOP + 0.05]
        self.q, far, lean = self.r.solve(site, p, 0.0, self.q, 80, 0.002)
        if far > 2e-4 or lean > 2e-3:
            raise RuntimeError(f"the arm does not start where the plan does: {far / MM:.1f} mm away")
        self.at, self.site = p.copy(), site
        self.before = self.q.copy()
        d.qpos[self.r.adr] = self.q
        d.ctrl[self.act] = self.q

    # -- small tools
    def at_base(self, p):
        """Where the plan believes a place in the shop's frame to be. cell/build.py lets the robot find this by touch."""
        return NEST + p

    def tool_is(self, which):
        """The change of tool is declared: the other head's weight and picture go away."""
        for name, body in (("vac", self.vac), ("drv", self.drv)):
            on = name == which
            self.m.body_mass[body] = CELL["vacuum" if name == "vac" else "driver"]["tool_mass"]["value"] if on else 1e-4
            for g in range(self.m.ngeom):
                if self.m.geom_bodyid[g] == body or (name == "drv" and self.m.geom_bodyid[g] == self.m.body("nose").id):
                    self.m.geom_rgba[g, 3] = 1.0 if on else 0.0
                    self.m.geom_matid[g] = self.m.geom_matid[g] if on else self.m.geom_matid[g]
                    self.m.geom_group[g] = 0 if on else 4
        self.tool = which

    def pin_to_world(self, eq, body, pos, quat):
        """A weld's own data: where the body is held in the world."""
        self.m.eq_data[eq, 0:3] = pos
        self.m.eq_data[eq, 3:6] = 0
        q = np.zeros(4)
        mujoco.mju_negQuat(q, np.array(quat, float))
        self.m.eq_data[eq, 6:10] = q

    def in_base(self, p):
        """A place in the world, in the shop's frame of the base as it really stands."""
        return self.d.xmat[self.base].reshape(3, 3).T @ (p - self.d.xpos[self.base])

    def lid_points(self, local):
        return self.d.xpos[self.lid] + local @ self.d.xmat[self.lid].reshape(3, 3).T

    # -- the forces that are formulas
    def moving(self, body, local):
        """Points fixed on a body: where they are, from its mass centre too, and how fast they go."""
        R = self.d.xmat[body].reshape(3, 3)
        arm = local @ R.T
        mujoco.mj_objectVelocity(self.m, self.d, mujoco.mjtObj.mjOBJ_XBODY, body, self.v6, 0)
        w, v = self.v6[:3], self.v6[3:]
        spin = np.array([[0, w[2], -w[1]], [-w[2], 0, w[0]], [w[1], -w[0], 0]])
        spot = self.d.xpos[body] + arm
        return spot, spot - self.d.xipos[body], v + arm @ spin

    @staticmethod
    def moment(arm, f):
        M = arm.T @ f
        return np.array([M[1, 2] - M[2, 1], M[2, 0] - M[0, 2], M[0, 1] - M[1, 0]])

    def forces(self):
        d = self.d
        self.push[:] = 0
        F, T = np.zeros(3), np.zeros(3)
        if self.cups is not None:
            head, ah, vt = self.moving(self.vac, self.cup_on_tool)
            spot, al, vl = self.moving(self.lid, self.cups)
            pull = (head - spot) * self.cup_k + (vt - vl) * self.cup_c
            hold = 0.0 if self.fault == "no vacuum" else self.hold
            if ((pull[:, 2] > hold) | (np.hypot(pull[:, 0], pull[:, 1]) > self.slip * np.maximum(hold - pull[:, 2], 0))).any():
                self.cups = None
                self.log.append(("the vacuum let go", round(d.time, 3)))
                d.xfrc_applied[self.vac] = 0
            else:
                F += pull.sum(0)
                T += self.moment(al, pull)
                d.xfrc_applied[self.vac, :3] = -F
                d.xfrc_applied[self.vac, 3:] = -self.moment(ah, pull)
                self.push = -pull.sum(0)
        else:
            d.xfrc_applied[self.vac] = 0
        Rb, pb = d.xmat[self.base].reshape(3, 3), d.xpos[self.base]
        if abs((d.xpos[self.lid] - pb)[2] - LID_TOP) < 0.012 and np.abs(self.in_base(d.xpos[self.lid])[:2] - MIDDLE[:2]).max() < 0.012:
            spot, al, v = self.moving(self.lid, self.foam)
            s = (spot - pb) @ Rb
            free, wide = self.foam_free, self.foam_wide
            off = ((s[:, :2] - self.foam_mid) * self.foam_out).sum(1)      # how far the ring has moved out over the rim
            on_stop = np.clip(off - self.foam_margin, 0, wide)
            N = (self.pressure((free - (s[:, 2] - RIM)) / free) * (wide - on_stop)
                 + self.pressure((free - (s[:, 2] - LID_IN)) / free) * on_stop) * self.foam_len
            N = np.maximum(N - np.where(N > 0, 200.0 / len(s) * v[:, 2], 0), 0)
            held = N > 0
            fresh = held & np.isnan(self.stick[:, 0])
            self.stick[fresh] = s[fresh, :2]
            self.stick[~held] = np.nan
            slide = np.where(held[:, None], s[:, :2] - self.stick, 0.0)
            shear = -slide * self.foam_k
            size = np.hypot(shear[:, 0], shear[:, 1])
            cap = self.foam_slip * N
            over = held & (size > cap)
            if over.any():
                shear[over] *= (cap[over] / size[over])[:, None]
                self.stick[over] = (s[:, :2] + shear / self.foam_k)[over]
            f = np.column_stack([shear - 0.5 * held[:, None] * v[:, :2], N]) @ Rb.T
            F += f.sum(0)
            T += self.moment(al, f)
        else:
            self.stick[:] = np.nan
        d.xfrc_applied[self.lid, :3] = F
        d.xfrc_applied[self.lid, 3:] = T

    def pressure(self, share):
        c = self.curve
        p = np.interp(share, c[:, 0], c[:, 1])
        far = share > c[-1, 0]
        if far.any():
            p[far] = c[-1, 1] + 2e7 * (share[far] - c[-1, 0])
        return p

    def servo(self, hold):
        """The joints' targets, with the slow correction that a maker's controller has, so that friction leaves no error."""
        kp, kv = self.m.actuator_gainprm[self.act, 0], -self.m.actuator_biasprm[self.act, 2]
        ahead = (self.q - self.before) / (ROUNDS * DT) * kv / kp
        self.before = self.q.copy()
        self.slow = np.clip(self.slow + 4.0 * (self.q - self.d.qpos[self.r.adr]) * ROUNDS * DT, -0.02, 0.02)
        self.d.ctrl[self.act] = self.q + self.slow + ahead + hold / kp

    # -- time
    def step(self, rounds=1):
        """One tick of the plan (4 ms): new joint targets, then eight steps of the world."""
        m, d = self.m, self.d
        for _ in range(rounds):
            self.q, self.far, self.lean = self.r.solve(self.site, self.at + self.astray, self.yaw[self.site], self.q, 2, 0.002)
            self.lost = max(self.lost, self.far)
            hold = np.zeros(self.n)
            if self.cups is not None:      # the plan knows the lid's weight
                self.r.d.qpos[self.r.adr] = self.q
                mujoco.mj_comPos(self.r.m, self.r.d)
                mujoco.mj_jacSite(self.r.m, self.r.d, self.r.jp, self.r.jr, self.r.m.site("vac").id)
                hold = self.r.jp[2, self.r.dof] * lid_mass() * 9.81
            self.servo(hold)
            for _ in range(ROUNDS):
                mujoco.mj_step1(m, d)     # the forces below need where things are now, not a step ago
                self.forces()
                mujoco.mj_step2(m, d)
                self.after()
            self.peak = np.maximum(self.peak, np.abs(d.qfrc_actuator[self.r.dof]) / self.limit)
            self.look()
            if self.film is not None and d.time >= self.next_frame:
                self.frames.append((d.time, d.qpos.copy(), self.tool))
                self.next_frame += self.film

    def after(self):
        """For build.py, which reads here what the solver found for a step."""

    def set_out(self, way):
        """For cell/hands.py: a straight move begins. A robot with an error of its own draws a new one on its way."""

    def on_the_way(self, u):
        """For cell/hands.py: the share of the move that is done."""

    def twist(self, torque):
        """For cell/hands.py: the torque on a screw, N m, which the hand that holds the driver has to take."""

    def look(self):
        """What touches what: the deepest that two solids sink into each other, and a pedestal's push on a part."""
        d = self.d
        if d.ncon:
            self.deep = max(self.deep, -float(d.contact.dist.min()))
            for k in np.where(self.hanging[d.contact.geom].any(axis=1))[0]:
                f6 = np.zeros(6)
                mujoco.mj_contactForce(self.m, d, int(k), f6)
                if abs(f6[0]) > self.side:
                    self.side = float(abs(f6[0]))
                    self.side_on = " on ".join(sorted(self.m.geom(int(g)).name for g in d.contact.geom[k]))

    def go(self, site, p, speed):
        """In a straight line at a set speed (m/s), with a soft start and stop."""
        if site != self.site:
            self.site = site
            self.at = self.r_now(site)
        start, p = self.at.copy(), np.array(p, float)
        far = np.linalg.norm(p - start)
        ticks = max(1, int(1.5 * far / speed / (ROUNDS * DT)))
        self.set_out(p - start)
        for k in range(ticks):
            u = (k + 1) / ticks
            self.at = start + (p - start) * (u * u * (3 - 2 * u))
            self.on_the_way(u * u * (3 - 2 * u))
            self.step()

    def r_now(self, site):
        self.r.d.qpos[self.r.adr] = self.q
        mujoco.mj_kinematics(self.r.m, self.r.d)
        return self.r.d.site_xpos[self.r.m.site(site).id] - self.astray

    def wait(self, seconds):
        self.step(max(1, int(seconds / (ROUNDS * DT))))

    def settle(self, near=0.0001, most=2.0):
        """Waits until the arm's own joints say that the tool stands where the plan put it, as a maker's controller does."""
        sid, end = self.m.site(self.site).id, self.d.time + most
        still = 0
        while still < 5 and self.d.time < end:
            self.step()
            still = still + 1 if np.linalg.norm(self.d.site_xpos[sid] - self.astray - self.at) < near else 0

    # -- the lid
    def place_lid(self):
        top = np.array([0, 0, LID_TOP])
        self.go("vac", TRAY + MIDDLE + top, 0.15)
        self.wait(0.2)
        slack = np.linalg.norm(self.d.site_xpos[self.m.site("vac").id] - self.d.xpos[self.lid])
        self.log.append(("tool to lid when the vacuum comes on, mm", round(slack / MM, 3)))
        self.cups = self.cup_at.copy()
        self.d.eq_active[self.m.equality("tray").id] = 0
        self.wait(0.2)
        self.go("vac", TRAY + MIDDLE + top + [0, 0, CLEAR], 0.2)
        self.go("vac", self.at_base(MIDDLE + top + [0, 0, CLEAR]), 0.3)
        if self.cups is None:
            return "dropped"
        self.wait(0.3)
        lag = self.d.site_xpos[self.m.site("vac").id] - self.astray - self.at_base(MIDDLE + top + [0, 0, CLEAR])
        self.log.append(("the tool's own error above the base, mm", [round(float(a) / MM, 3) for a in lag]))
        weight = lid_mass() * 9.81
        tick = ROUNDS * DT
        full = NEST[2] + LID_TOP + fact("foam", "free") - (LID_IN - RIM)      # the lid just touches the free gasket
        while self.at[2] > NEST[2] + LID_TOP - 0.003:
            slow = 0.05 if self.at[2] > full + 0.045 else (0.03 if self.at[2] > full + 0.002 else 0.008)
            self.at[2] -= slow * tick
            feel = self.push + [0, 0, weight]      # + up: something carries the lid
            if np.hypot(feel[0], feel[1]) > 1.0:
                self.at[:2] += np.clip(feel[:2], -20, 20) * tick / 2000.0      # give way sideways
            self.step()
            if self.cups is None:
                return "dropped"
            if feel[2] > 12.0:
                break
        z = self.lid_points(np.array([[0, 0, 0.0]]))[0, 2] - full
        self.log.append(("lid's height above first touch when it was let go, mm", round(z / MM, 3)))
        self.stopped = round(float(z / MM), 3)
        self.at_stop = self.state()
        if z > 0.0015:                 # it stands on something it should not: the plan takes it back up and stops
            self.go("vac", self.at + [0, 0, 0.05], 0.1)
            return "stopped high"
        self.cups = None
        self.wait(0.1)
        self.go("vac", self.at + [0, 0, 0.05], 0.15)
        self.wait(0.1)
        return "placed"

    # -- the screws
    def turn_screw(self, i, kind=LID_SCREWS):
        m, d = self.m, self.d
        size, tag = kind.size, "" if kind.name == "screw" else kind.name
        body, hold, grip = m.body(f"{kind.name}{i}").id, m.equality(f"{tag}hold{i}").id, m.equality(f"{tag}grip{i}").id
        say = {"screw": i + 1, "started": False, "turns": 0.0, "torque_nm": 0.0, "clamp_n": 0.0, "why": "", "leans_deg": 0.0, "press_n": 0.0}
        s = kind.at(i) + [0, 0, size["head_h"]]
        self.go("drv", s + [0, 0, 0.04], 0.6)
        self.go("drv", s, 0.15)
        self.settle()                   # a screw that is gripped while the arm still moves sits off the nose's axis
        nose = m.body("nose").id
        # the vacuum nose takes the screw as it stands
        rel = np.zeros(4)
        inv = np.zeros(4)
        mujoco.mju_negQuat(inv, d.xquat[body])
        mujoco.mju_mulQuat(rel, inv, d.xquat[nose])
        m.eq_data[grip, 0:3] = d.xmat[nose].reshape(3, 3).T @ (d.xpos[body] - d.xpos[nose])
        m.eq_data[grip, 3:6] = 0
        m.eq_data[grip, 6:10] = rel
        d.eq_active[grip], d.eq_active[hold] = 1, 0
        x, y, _ = kind.holes[i]
        home = self.at_base(np.array([x, y, kind.top + size["head_h"]]))
        self.go("drv", s + [0, 0, 0.04], 0.2)
        self.go("drv", home + [0, 0, 0.04], 0.6)
        self.go("drv", home + [0, 0, size["long"] + 0.003], 0.15)
        self.settle()
        tick = ROUNDS * DT
        push, along = kind.push, fact("driver", "nose_stiff")[1]
        nx, ny, _ = kind.nuts[i]
        zslide = m.joint("nz").qposadr[0]
        tip_local = np.array([0, 0, -size["long"]])
        t0, search, target = d.time, 0.0, self.at.copy()
        base = m.body("base").id
        while True:
            press = -d.qpos[zslide] * along
            say["press_n"] = round(max(say["press_n"], press), 1)
            tip = self.in_base(d.xpos[body] + d.xmat[body].reshape(3, 3) @ tip_local)
            lean = math.degrees(math.acos(min(1.0, d.xmat[body].reshape(3, 3)[2, 2])))
            if tip[2] <= size["nut_top"] + 1e-5 and math.hypot(tip[0] - nx, tip[1] - ny) < size["nut_mouth_r"] - size["tip_r"]:
                say["leans_deg"] = round(lean, 3)
                if lean > size["start_tilt"]:
                    say["why"] = "leans too far to start"
                    break
                say["started"] = True
                break
            # it holds the push at its set force, down and back up: a soft arm springs after the force has risen
            target[2] -= float(np.clip(5.0 * (push - press) / along, -0.01, 0.01)) * tick
            if press > 0.8 * push:              # it stands on something: look round in a growing circle
                search += tick
                a, r = 2 * math.pi * 1.5 * search, min(0.0002 * search, 0.0007)
                self.at[:2] = target[:2] + [r * math.cos(a), r * math.sin(a)]
            self.at[2] = target[2]
            self.step()
            if d.time - t0 > 5.0:
                say["why"] = "stands on the lid" if tip[2] > kind.top - PLATE + 0.0005 else "stands on the nut or the rim"
                say["tip_mm"] = [round(float(v) / MM, 3) for v in (tip[0] - nx, tip[1] - ny, tip[2])]
                break
        if say["started"]:
            self.drive(i, say, body, hold, kind)
        if say["why"]:
            # the plan gives the screw up: it goes back up with the nose, and is set aside
            self.go("drv", self.at + [0, 0, 0.04], 0.15)
            self.pin_to_world(hold, body, kind.stand + [0.015 * i, -0.05, 0.02], [1, 0, 0, 0])
            d.eq_active[grip], d.eq_active[hold] = 0, 1
            adr = m.joint(f"{tag}s{i}").qposadr[0]
            d.qpos[adr:adr + 7] = np.concatenate([kind.stand + [0.015 * i, -0.05, 0.02], [1, 0, 0, 0]])
            mujoco.mj_forward(m, d)
        else:
            d.eq_active[grip] = 0
            m.geom_contype[m.geom(f"{tag}shank{i}").id] = 0      # tight now: its head holds the lid, and its shank is left out to save time
            self.go("drv", self.at + [0, 0, 0.04], 0.15)
        return say

    def drive(self, i, say, body, hold, kind=LID_SCREWS):
        """In the thread: the screw goes 0.7 mm down the nut's axis a turn, and the force that this takes sets the torque."""
        m, d = self.m, self.d
        base = m.body("base").id
        R0, p0 = d.xmat[base].reshape(3, 3).copy(), d.xpos[base].copy()
        start = d.xpos[body].copy()
        nut, size = kind.nuts[i], kind.size
        axis = p0 + R0 @ np.array([nut[0], nut[1], 0])
        catch = self.rng.uniform(0, size["first_turn"])
        turns, tick = 0.0, ROUNDS * DT
        self.pin_to_world(hold, body, start, d.xquat[body])
        q0 = d.xquat[body].copy()
        d.eq_active[hold] = 1
        lead = self.at[2] - start[2]
        limit, K = kind.torque, kind.factor
        speed = kind.speed
        F = 0.0
        while turns < 12:
            self.q, _, _ = self.r.solve("drv", self.at + self.astray, self.yaw["drv"], self.q, 2, 0.002)
            self.servo(0.0)
            done = False
            for _ in range(ROUNDS):
                turns += speed * DT
                in_thread = max(0.0, turns - catch)
                u = min(1.0, in_thread)           # over its first turn the thread draws the screw onto the nut's axis
                p = start.copy()
                p[:2] += (axis[:2] - start[:2]) * u
                p[2] -= size["pitch"] * in_thread
                quat = q0 * (1 - u) + np.array([1.0, 0, 0, 0]) * u * np.sign(q0[0])
                self.pin_to_world(hold, body, p, quat / np.linalg.norm(quat))
                mujoco.mj_step1(m, d)     # the forces below need where things are now, not a step ago
                self.forces()
                mujoco.mj_step2(m, d)
                self.after()
                rows = np.where((d.efc_type[:d.nefc] == mujoco.mjtConstraint.mjCNSTR_EQUALITY) & (d.efc_id[:d.nefc] == hold))[0]
                F = abs(float(d.efc_force[rows[2]])) if len(rows) >= 3 else 0.0
                say["torque_nm"] = K * kind.wide * F
                self.twist(say["torque_nm"])
                if say["torque_nm"] >= limit:
                    done = True
                    break
            self.at[2] = d.xpos[body][2] + min(lead, size["head_h"] + 0.001)
            self.look()
            if self.film is not None and d.time >= self.next_frame:
                self.frames.append((d.time, d.qpos.copy(), self.tool))
                self.next_frame += self.film
            if done:
                break
        self.twist(0.0)
        say["turns"] = round(turns - catch, 3)
        say["torque_nm"] = round(min(say["torque_nm"], limit) if done else say["torque_nm"], 3)
        say["clamp_n"] = round(say["torque_nm"] / (K * kind.wide), 0)
        if not done:
            say["why"] = "turned without getting tight"

    # -- the whole of it, and what is left at the end
    def run(self, how):
        t = time.time()
        said = self.place_lid()
        after = self.state()
        times = {"lid_s": round(self.d.time, 2)}
        screws = []
        if how == "full" and said == "placed":
            self.tool_is("drv")
            self.site = "drv"
            self.at = self.r_now("drv")
            for i in ORDER:
                screws.append(self.turn_screw(i))
            self.wait(0.2)
        times["all_s"] = round(self.d.time, 2)
        end = self.state()
        for s in screws:
            b = self.m.body(f"screw{s['screw'] - 1}").id
            under = self.lid_points(np.array([[HOLES[s["screw"] - 1][0] - LONG / 2, HOLES[s["screw"] - 1][1] - WIDE / 2, 0.0]]))[0]
            s["head_off_lid_mm"] = round(float(self.d.xpos[b][2] - under[2]) / MM, 3) if not s["why"] else None
        return {"arm": self.arm, "way": self.way, "fault": self.fault, "shift_mm": [round(float(a) / MM, 4) for a in self.shift[:2]],
                "turn_deg": round(math.degrees(self.turn), 4), "asked": how, "lid": said, "stopped_mm": self.stopped, "after_lid": self.at_stop if said == "stopped high" else after, "end": end,
                "screws": sorted(screws, key=lambda s: s["screw"]), "times": times,
                "peak_torque_share": [round(float(a), 3) for a in self.peak], "side_push_n": round(self.side, 1), "side_push": self.side_on,
                "deepest_mm": round(self.deep / MM, 4), "off_plan_mm": round(self.lost / MM, 3), "log": self.log, "wall_s": round(time.time() - t, 1)}

    def state(self):
        """The lid's corners in the base's own frame: how far off (mm) and how high above the hard stop (mm)."""
        c = np.array([[x, y, -PLATE] for x in (-LONG / 2, LONG / 2) for y in (-WIDE / 2, WIDE / 2)])
        rows = []
        for p, at in zip(self.lid_points(c), c):
            s = self.in_base(p)
            rows.append([round(float(v) / MM, 4) for v in (s[0] - at[0] - LONG / 2, s[1] - at[1] - WIDE / 2, s[2] - LID_IN)])
        return {"corners_mm": rows}


# ---------------------------------------------------------------- many trials

def one(job):
    arm, way, mm, seed, how, out = job
    place = json.load(open(os.path.join(out, f"reach-{arm}.json")))
    rng = np.random.default_rng([seed, 11])
    a = rng.uniform(0, 2 * math.pi)
    shift = (mm * MM * math.cos(a), mm * MM * math.sin(a))
    turn = math.radians(fact("error", "turn")) * mm * rng.uniform(-1, 1)
    try:
        row = Trial(arm, place, way, shift, turn, seed).run(how)
    except Exception as e:                  # a scene that blows up is a result too, and is said
        row = {"arm": arm, "way": way, "asked": how, "broke": f"{type(e).__name__}: {e}"}
    row.update({"mm": mm, "seed": seed})
    return row


def trials(out, arms, ways, mms, n, how, jobs):
    todo = [(a, w, mm, s, how, out) for a in arms for w in ways for mm in mms for s in range(n if mm > 0 else 1)]
    t = time.time()
    with Pool(jobs) as pool:
        rows = pool.map(one, todo, chunksize=1)
    name = f"trials-{how}-{'+'.join(arms)}-{'+'.join(ways)}.json"
    write(os.path.join(out, name), {"about": "Raw end states from cell/run.py. Nothing here is judged.", "mujoco": mujoco.__version__, "rows": rows})
    print(name, len(rows), "trials", round(time.time() - t, 1), "s", flush=True)
    return rows


if __name__ == "__main__":
    what, args = sys.argv[1], sys.argv[2:]
    if what == "reach":
        reach(args[0], args[1])
    elif what == "posture":
        path = os.path.join(args[1], f"reach-{args[0]}.json")
        best = json.load(open(path))
        best.update(posture(args[0], best["foot"], best["tool_turn"]))
        write(path, best)
        print(json.dumps(best))
    elif what == "trials":
        how = args[5] if len(args) > 5 else "full"
        trials(args[0], args[1].split(","), args[2].split(","), [float(x) for x in args[3].split(",")], int(args[4]), how, int(args[6]) if len(args) > 6 else 4)
    elif what == "canaries":
        out = args[0]
        place = json.load(open(os.path.join(out, "reach-ur5e.json")))
        only = args[1] if len(args) > 1 else ""
        rows = []
        if only in ("", "no vacuum"):
            rows.append(Trial("ur5e", place, "none", (0, 0), 0.0, 1, "no vacuum").run("lid"))
        if only in ("", "fat screw"):
            t = Trial("ur5e", place, "none", (0, 0), 0.0, 1, "fat screw")
            row = t.run("lid")
            t.tool_is("drv")
            t.site, t.at = "drv", t.r_now("drv")
            row["screws"] = [t.turn_screw(1)]
            rows.append(row)
        if only in ("", "same twice"):
            a, b = (Trial("ur5e", place, "none", (3e-4, 0), 0.0, 1) for _ in range(2))
            ra, rb = a.run("lid"), b.run("lid")
            rows.append({"fault": "same twice", "same": bool(np.array_equal(a.d.qpos, b.d.qpos)), "digest": hashlib.sha256(a.d.qpos.tobytes()).hexdigest()[:16]})
        write(os.path.join(out, f"canaries{'-' + only.replace(' ', '-') if only else ''}.json"), {"rows": rows})
        for r in rows:
            print(json.dumps({k: r[k] for k in r if k in ("fault", "lid", "screws", "same", "digest", "log")}))
